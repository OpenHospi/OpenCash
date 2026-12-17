// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{
    Account, AuditAction, AuditRecord, Grant, JournalEntry, JournalEntryId, JournalLine, Kostenplaats, Role, User,
    VerenigingId,
};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use super::database::check_now;
use super::verenigingen::{member, vereniging};

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn account(number: &str) -> laravel::Result<String> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id
        .to_string())
}

async fn amounts(entry: JournalEntryId) -> laravel::Result<Vec<i64>> {
    Ok(JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry))
        .order_by(JournalLine::id)
        .get()
        .await?
        .into_iter()
        .map(|line| line.amount)
        .collect())
}

/// Posts "Drukwerk almanak", € 245 from the bank, and returns its id.
async fn drukwerk(app: &Application, a: VerenigingId, pen: &User) -> laravel::Result<(JournalEntryId, String, String)> {
    let (bank, print) = a
        .scope(async || Ok((account("1100").await?, account("4300").await?)))
        .await?;
    app.post("/boekingen")
        .acting_as(pen)
        .with_session(session(a))
        .json(json!({
            "kind": "uit", "date": "2026-09-30", "description": "Drukwerk almanak", "from": bank,
            "lines": [{ "account": print, "cents": "24500" }],
        }))
        .await
        .assert_redirect_to("/boekingen");
    let id = a
        .scope(async || Ok(JournalEntry::query().first_or_fail().await?.id))
        .await?;

    Ok((id, bank, print))
}

fn correction(bank: &str, print: &str, kostenplaats: Option<String>, reason: &str) -> Value {
    json!({
        "reason": reason, "date": "2026-10-03", "description": "Drukwerk almanak",
        "lines": [
            { "account": print, "kostenplaats": kostenplaats, "debit": "25400" },
            { "account": bank, "credit": "25400" },
        ],
    })
}

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1; owner decision 2026-12-16 on #124: Corrigeren posts
// the reversal and the corrected entry together with a reason, and the original never changes.
#[laravel::test]
async fn corrigeren_posts_the_reversal_and_the_corrected_entry_with_the_reason(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (original, bank, print) = drukwerk(&app, a, &pen).await?;
    let almanak = a
        .scope(async || Ok(Kostenplaats::seed(a, 340, "Almanakcommissie").await?.id))
        .await?;

    app.post(format!("/boekingen/{original}/correctie"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(correction(
            &bank,
            &print,
            Some(almanak.to_string()),
            "Verkeerde kostenplaats en bedrag.",
        ))
        .await
        .assert_redirect();

    let (reversal, corrected) = a
        .scope(async || {
            check_now().await?;
            let entries = JournalEntry::query().order_by(JournalEntry::number).get().await?;
            assert_eq!(entries.len(), 3);
            let (first, reversal, corrected) = (&entries[0], &entries[1], &entries[2]);
            assert_eq!(first.id, original);
            assert_eq!(amounts(original).await?, [24500, -24500], "the original never changes");
            assert_eq!(first.reason, None);
            assert_eq!(reversal.reverses, Some(original));
            assert_eq!(amounts(reversal.id).await?, [-24500, 24500]);
            assert_eq!(reversal.booked_on, date(2026, 10, 3));
            assert_eq!(corrected.corrects, Some(original));
            assert_eq!(amounts(corrected.id).await?, [25400, -25400]);
            for entry in [reversal, corrected] {
                assert_eq!(
                    entry.decrypt_reason().await?.as_deref(),
                    Some("Verkeerde kostenplaats en bedrag.")
                );
                let stored = String::from_utf8_lossy(entry.reason.as_deref().unwrap_or_default()).into_owned();
                assert!(!stored.contains("Verkeerde"), "the reason is encrypted");
            }
            let actions: Vec<_> = AuditRecord::query()
                .order_by(AuditRecord::id.asc())
                .get()
                .await?
                .into_iter()
                .map(|record| record.action)
                .collect();
            assert!(actions.ends_with(&[AuditAction::JournalEntryReversed, AuditAction::JournalEntryCorrected]));
            Ok((reversal.id, corrected.id))
        })
        .await?;

    app.get(format!("/boekingen/{original}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Boekingen/Show")
        .equals("entry.number", "2026-0001")
        .equals("entry.description", "Drukwerk almanak")
        .equals("entry.postedBy", "Pen")
        .equals("entry.reason", Value::Null)
        .equals("entry.reversedBy.number", "2026-0002")
        .equals("entry.correctedBy.number", "2026-0003")
        .equals("entry.lines.0.debit", 24500)
        .equals("entry.lines.1.credit", 24500)
        .equals("entry.total", 24500)
        .equals("canCorrect", false);
    app.get(format!("/boekingen/{corrected}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("entry.corrects.number", "2026-0001")
        .equals("entry.reason", "Verkeerde kostenplaats en bedrag.")
        .equals("entry.lines.0.kostenplaats", "340 Almanakcommissie")
        .equals("canCorrect", true);
    app.get(format!("/boekingen/{reversal}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("entry.reverses.number", "2026-0001")
        .equals("canCorrect", false);

    Ok(())
}

#[laravel::test]
async fn corrigeren_needs_a_reason_and_answers_an_entry_once(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (original, bank, print) = drukwerk(&app, a, &pen).await?;
    let path = format!("/boekingen/{original}/correctie");

    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(correction(&bank, &print, None, ""))
        .await
        .assert_invalid(&["reason"]);
    a.scope(async || {
        assert_eq!(
            JournalEntry::query().count().await?,
            1,
            "nothing posted without a reason"
        );
        Ok(())
    })
    .await?;

    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(correction(&bank, &print, None, "Bedrag"))
        .await
        .assert_redirect();
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(correction(&bank, &print, None, "Nog eens"))
        .await
        .assert_unprocessable();
    let reversal = a
        .scope(async || {
            Ok(JournalEntry::query()
                .filter(JournalEntry::reverses.eq(original))
                .first_or_fail()
                .await?
                .id)
        })
        .await?;
    app.post(format!("/boekingen/{reversal}/correctie"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(correction(&bank, &print, None, "Tegenboeking"))
        .await
        .assert_unprocessable();

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 3);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn every_ledger_role_reads_an_entry_and_only_who_books_corrects_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (original, bank, print) = drukwerk(&app, a, &pen).await?;
    let (kas, aspirant, bestuur, nobody) = a
        .scope(async || {
            let kas = member("kas").await?;
            Role::grant(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = member("aspirant").await?;
            Role::grant(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let bestuur = member("bestuur").await?;
            Role::grant(&pen, bestuur.id, Grant::Bestuur).await?;
            Ok((kas, aspirant, bestuur, member("nobody").await?))
        })
        .await?;
    let show = format!("/boekingen/{original}");
    let correct = format!("/boekingen/{original}/correctie");

    for user in [&kas, &aspirant, &bestuur] {
        app.get(&show)
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("canCorrect", false);
        app.get(&correct)
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
        app.post(&correct)
            .acting_as(user)
            .with_session(session(a))
            .json(correction(&bank, &print, None, "Bedrag"))
            .await
            .assert_forbidden();
    }
    app.get(&show)
        .acting_as(&nobody)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.get(&correct)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Boekingen/Create")
        .equals("correction.number", "2026-0001")
        .equals("correction.form.kind", "memoriaal")
        .equals("correction.form.lines.0.debit", 24500)
        .equals("correction.form.lines.1.credit", 24500);
    // Another vereniging finds no such entry.
    app.get(&show)
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();
    app.post(&correct)
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(correction(&bank, &print, None, "Overgenomen"))
        .await
        .assert_not_found();

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1);
        Ok(())
    })
    .await?;
    b.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await
}
