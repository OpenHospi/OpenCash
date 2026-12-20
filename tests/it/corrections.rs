// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::report::btw_figures;
use app::models::{
    Account, AuditAction, AuditRecord, BtwPlicht, BtwStatus, Grant, JournalEntry, JournalEntryId, JournalLine,
    Kostenplaats, NewEntry, NewLine, User, VerenigingId,
};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::database::check_now;
use super::relaties::add;
use super::verenigingen::{give_role, member, vereniging};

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
        .map(|line| line.amount.get())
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

    let boekjaar = a
        .scope(async || Ok(JournalEntry::query().first_or_fail().await?.boekjaar_id))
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
        .equals("entry.boekjaar", json!(boekjaar))
        .equals("entry.lines.0.account", print.parse::<i64>().expect("account id"))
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
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let bestuur = member("bestuur").await?;
            give_role(&pen, bestuur.id, Grant::Bestuur).await?;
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

/// The btw per rubriek of the fourth quarter of 2026, as the aangifte shows it.
pub async fn btw_per_rubriek(a: VerenigingId) -> laravel::Result<Vec<(String, i64)>> {
    let mut figures: Vec<_> = a
        .scope(async || btw_figures(a, date(2026, 10, 1), date(2026, 12, 31)).await)
        .await?
        .into_iter()
        .map(|figure| (figure.rubriek, figure.btw.get()))
        .collect();
    figures.sort();
    Ok(figures)
}

// NOTE: Wet OB 1968 art. 15 lid 1 and GSP OB aangifte & Suppletie 2025_3 rubriek 5b: the
// voorbelasting of the tijdvak is the btw of the invoices booked in it, so a correction takes the
// original's btw out with its reversal and books the corrected btw in the same rubriek.
#[laravel::test]
async fn corrigeren_keeps_the_btw_rubriek_of_the_lines_it_corrects(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, print, btw) = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            Ok((account("1100").await?, account("4300").await?, account("1610").await?))
        })
        .await?;
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "kind": "uit", "date": "2026-10-01", "description": "Drukwerk almanak", "from": bank,
            "lines": [{ "account": print, "cents": "24200", "btw": "hoog" }],
        }))
        .await
        .assert_redirect_to("/boekingen");
    let original = a
        .scope(async || Ok(JournalEntry::query().first_or_fail().await?.id))
        .await?;
    assert_eq!(btw_per_rubriek(a).await?, [("5b".to_owned(), 4_200)]);

    app.get(format!("/boekingen/{original}/correctie"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("correction.form.lines.0.debit", 20_000)
        .equals("correction.form.lines.0.rubriek", "5b")
        .equals("correction.form.lines.1.debit", 4_200)
        .equals("correction.form.lines.1.rubriek", "5b")
        .equals("correction.form.lines.2.credit", 24_200)
        .equals("correction.form.lines.2.rubriek", Value::Null);
    app.post(format!("/boekingen/{original}/correctie"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "reason": "Bedrag van de factuur", "date": "2026-10-03", "description": "Drukwerk almanak",
            "lines": [
                { "account": print, "debit": "30000", "rubriek": "5b" },
                { "account": btw, "debit": "6300", "rubriek": "5b" },
                { "account": bank, "credit": "36300" },
            ],
        }))
        .await
        .assert_redirect();

    a.scope(async || {
        let reversal = JournalEntry::query()
            .filter(JournalEntry::reverses.eq(original))
            .first_or_fail()
            .await?;
        let codes: Vec<_> = JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(reversal.id))
            .order_by(JournalLine::id)
            .get()
            .await?
            .into_iter()
            .map(|line| line.btw_code)
            .collect();
        assert_eq!(codes, [Some("5b".to_owned()), Some("5b".to_owned()), None]);
        Ok(())
    })
    .await?;
    assert_eq!(
        btw_per_rubriek(a).await?,
        [("5b".to_owned(), 6_300)],
        "the tijdvak holds the corrected btw, not nothing"
    );

    Ok(())
}

#[laravel::test]
async fn a_corrected_line_takes_only_a_rubriek_of_the_aangifte_while_btw_plichtig(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (original, bank, print) = drukwerk(&app, a, &pen).await?;
    let path = format!("/boekingen/{original}/correctie");
    let with_rubriek = |rubriek: &str| {
        json!({
            "reason": "Bedrag", "date": "2026-10-03", "description": "Drukwerk almanak",
            "lines": [
                { "account": print, "debit": "25400", "rubriek": rubriek },
                { "account": bank, "credit": "25400" },
            ],
        })
    };

    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(with_rubriek("5b"))
        .await
        .assert_invalid(&["lines.0.rubriek"]);
    a.scope(async || BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    // 5a is the sum of 1a to 4b, so no line counts in it.
    for rubriek in ["5a", "6a", "1"] {
        app.post(&path)
            .acting_as(&pen)
            .with_session(session(a))
            .json(with_rubriek(rubriek))
            .await
            .assert_invalid(&["lines.0.rubriek"]);
    }

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1, "nothing posted");
        Ok(())
    })
    .await
}

// NOTE: RGS 3.9 and BW 2:378 lid 1: the verloop of a reserve reads from the mutatie codes of its
// lines, so a correction books the corrected movement under the code the original had.
#[laravel::test]
async fn corrigeren_keeps_the_rgs_mutatie_of_the_lines_it_corrects(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (original, lustrum, result) = a
        .scope(async || {
            let (lustrum, result) = (account("0510").await?, account("0590").await?);
            let line = |account: &str, side, mutatie: Option<&str>| NewLine {
                account: account.parse().expect("an account id"),
                booking: Signed::new(side, Amount::new(50_000).expect("a positive amount")),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: mutatie.map(str::to_owned),
                relatie: None,
            };
            let entry = NewEntry::new(
                date(2026, 10, 1),
                "Resultaatbestemming".to_owned(),
                vec![
                    line(&lustrum, Side::Credit, Some("BEivBerBerTad")),
                    line(&result, Side::Debit, None),
                ],
            )?;
            let original = JournalEntry::post(&pen, "corrections-test", entry).await?;
            Ok((original.id, lustrum, result))
        })
        .await?;
    let path = format!("/boekingen/{original}/correctie");

    app.get(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("correction.form.lines.0.rgs_mutatie", "BEivBerBerTad")
        .equals("correction.form.lines.1.rgs_mutatie", Value::Null);
    let with_mutatie = |mutatie: &str, reason: &str| {
        json!({
            "reason": reason, "date": "2026-10-03", "description": "Resultaatbestemming",
            "lines": [
                { "account": lustrum, "credit": "60000", "rgs_mutatie": mutatie },
                { "account": result, "debit": "60000" },
            ],
        })
    };
    // A code under another account's RGS code, and the account's own code, are no mutatie of it.
    for mutatie in ["BMvaBeiVvpIna", "BEivBerBer"] {
        app.post(&path)
            .acting_as(&pen)
            .with_session(session(a))
            .json(with_mutatie(mutatie, "Bedrag"))
            .await
            .assert_invalid(&["lines.0.rgs_mutatie"]);
    }
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1, "nothing posted");
        Ok(())
    })
    .await?;
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(with_mutatie("BEivBerBerTad", "Bedrag"))
        .await
        .assert_redirect();

    a.scope(async || {
        check_now().await?;
        let corrected = JournalEntry::query()
            .filter(JournalEntry::corrects.eq(original))
            .first_or_fail()
            .await?;
        let lines: Vec<_> = JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(corrected.id))
            .order_by(JournalLine::id)
            .get()
            .await?
            .into_iter()
            .map(|line| (line.amount.get(), line.rgs_version, line.rgs_mutatie))
            .collect();
        assert_eq!(
            lines,
            [
                (-60_000, Some("3.9".to_owned()), Some("BEivBerBerTad".to_owned())),
                (60_000, None, None),
            ]
        );
        Ok(())
    })
    .await
}

// NOTE: #973 (owner, 2026-12-19): a correction keeps the relatie of each line it corrects, in the
// reversal and in the form it starts from, so the open items per relatie stay right.
#[laravel::test]
async fn corrigeren_keeps_the_relatie_of_the_lines_it_corrects(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let sponsor = add(&app, &pen, a, "Sponsor Fietsenmaker").await?;
    let (debiteuren, sponsoring) = a
        .scope(async || Ok((account("1200").await?, account("8200").await?)))
        .await?;
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "kind": "memoriaal", "date": "2026-09-30", "description": "Sponsoring",
            "lines": [
                { "account": debiteuren, "debit": "500", "relatie": sponsor.to_string() },
                { "account": sponsoring, "credit": "500" },
            ],
        }))
        .await
        .assert_redirect_to("/boekingen");
    let original = a
        .scope(async || Ok(JournalEntry::query().first_or_fail().await?.id))
        .await?;
    let path = format!("/boekingen/{original}/correctie");

    app.get(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("correction.form.lines.0.relatie", json!(sponsor))
        .equals("correction.form.lines.1.relatie", Value::Null);
    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "reason": "Bedrag", "date": "2026-10-03", "description": "Sponsoring",
            "lines": [
                { "account": debiteuren, "debit": "600", "relatie": sponsor.to_string() },
                { "account": sponsoring, "credit": "600" },
            ],
        }))
        .await
        .assert_redirect();

    a.scope(async || {
        check_now().await?;
        let mut named = Vec::new();
        for entry in JournalEntry::query().order_by(JournalEntry::id).get().await? {
            let lines = JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(entry.id))
                .order_by(JournalLine::id)
                .get()
                .await?;
            named.push(lines.into_iter().map(|line| line.relatie_id).collect::<Vec<_>>());
        }
        assert_eq!(
            named,
            [
                vec![Some(sponsor), None],
                vec![Some(sponsor), None],
                vec![Some(sponsor), None]
            ],
            "the original, its reversal and the corrected entry"
        );
        Ok(())
    })
    .await
}
