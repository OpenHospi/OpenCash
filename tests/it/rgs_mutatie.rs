// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{Account, AccountId, JournalEntry, JournalEntryId, JournalLine, NewEntry, NewLine};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};

use super::database::check_now;
use super::verenigingen::vereniging;

/// A day in the first boekjaar, which runs from 2026-09-01 to 2027-08-31.
const ON: Date = date(2026, 10, 1);
const SOURCE: &str = "rgs-mutatie-test";

fn line(account: AccountId, side: Side, cents: i64, rgs_mutatie: Option<&str>) -> NewLine {
    NewLine {
        account,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: rgs_mutatie.map(str::to_owned),
        relatie: None,
    }
}

async fn account(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

/// Moves `cents` between the bestemmingsreserve lustrum (0510, `BEivBerBer`) and the result of
/// the year (0590), with the reserve's line marked `mutatie`.
async fn reserve(side: Side, cents: i64, mutatie: &str) -> laravel::Result<NewEntry> {
    let other = if side == Side::Credit {
        Side::Debit
    } else {
        Side::Credit
    };
    let lines = vec![
        line(account("0510").await?, side, cents, Some(mutatie)),
        line(account("0590").await?, other, cents, None),
    ];

    Ok(NewEntry::new(ON, "Resultaatbestemming".to_owned(), lines)?)
}

async fn lines_of(entry: JournalEntryId) -> laravel::Result<Vec<JournalLine>> {
    JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry))
        .order_by(JournalLine::id)
        .get()
        .await
}

// NOTE: BW 2:378 lid 1: the toelichting gives the verloop of each reserve, which the mutatie codes
// under BEivBerBer (Tad toevoeging, Oad onttrekking) read from the lines.
#[laravel::test]
async fn the_movement_of_a_reserve_reads_per_mutatie_code(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        JournalEntry::post(&pen, SOURCE, reserve(Side::Credit, 50_000, "BEivBerBerTad").await?).await?;
        JournalEntry::post(&pen, SOURCE, reserve(Side::Credit, 7_500, "BEivBerBerTad").await?).await?;
        JournalEntry::post(&pen, SOURCE, reserve(Side::Debit, 20_000, "BEivBerBerOad").await?).await?;
        check_now().await?;

        let lustrum = account("0510").await?;
        let verloop = db::query!(
            "SELECT string_agg(rgs_version || ' ' || rgs_mutatie || ' ' || total, ', ' ORDER BY rgs_mutatie)
             FROM (SELECT rgs_version, rgs_mutatie, sum(amount) AS total FROM journal_lines
                   WHERE account_id = {lustrum} GROUP BY rgs_version, rgs_mutatie) t"
        )
        .scalar::<String>()
        .await?;
        assert_eq!(
            verloop.as_deref(),
            Some("3.9 BEivBerBerOad 20000, 3.9 BEivBerBerTad -57500")
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_database_refuses_a_mutatie_code_out_of_line(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    for (number, mutatie, why) in [
        ("0510", "BMvaBeiVvpIna", "a code under another account code"),
        ("0510", "BEivBerBer", "the account code itself, not level 5"),
        ("0510", "BEivBer", "a code above the account code"),
        ("0510", "BEivBerBerXyz", "no RGS code"),
        ("4000", "BEivBerBerTad", "a result account"),
    ] {
        let refused = a
            .scope(async || {
                let entry = NewEntry::new(
                    ON,
                    "Mutatie".to_owned(),
                    vec![
                        line(account(number).await?, Side::Debit, 1_000, Some(mutatie)),
                        line(account("1000").await?, Side::Credit, 1_000, None),
                    ],
                )?;
                JournalEntry::post(&pen, SOURCE, entry).await
            })
            .await;
        assert!(db::is_check_violation(&refused.unwrap_err()), "{why}");
    }
    assert_eq!(a.scope(async || JournalLine::query().count().await).await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_a_mutatie_code_of_another_rgs_version(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    let refused = a
        .scope(async || {
            let (lustrum, user, description) = (account("0510").await?, pen.id, vec![1_u8; 30]);
            let entry = db::query!(
                "INSERT INTO journal_entries (booked_on, description, posted_by, line_count)
                 VALUES ('2026-10-01', {description}, {user}, 2) RETURNING id"
            )
            .scalar::<JournalEntryId>()
            .await?
            .or_abort(500)?;
            db::query!(
                "INSERT INTO journal_lines (journal_entry_id, account_id, amount, rgs_version, rgs_mutatie)
                 VALUES ({entry}, {lustrum}, -1000, '3.8', 'BEivBerBerTad')"
            )
            .insert()
            .await
        })
        .await;
    assert!(db::is_check_violation(&refused.unwrap_err()));

    Ok(())
}

#[laravel::test]
async fn a_reversal_keeps_the_mutatie_codes(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let original = JournalEntry::post(&pen, SOURCE, reserve(Side::Credit, 12_345, "BEivBerBerTad").await?).await?;
        let reversal = JournalEntry::reverse(&pen, SOURCE, original.id, ON, "Correctie".to_owned()).await?;
        check_now().await?;

        let codes = async |entry| -> laravel::Result<Vec<_>> {
            Ok(lines_of(entry)
                .await?
                .into_iter()
                .map(|line| (line.account_id, line.rgs_version, line.rgs_mutatie))
                .collect())
        };
        assert_eq!(codes(reversal.id).await?, codes(original.id).await?);
        assert_eq!(codes(reversal.id).await?[0].2.as_deref(), Some("BEivBerBerTad"));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_reversal_keeps_the_rgs_version_after_the_account_moves_on(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let original = JournalEntry::post(&pen, SOURCE, reserve(Side::Credit, 4_000, "BEivBerBerTad").await?).await?;
        // A synthetic next RGS version with the same codes, loaded as the owner of the tables; the
        // test's transaction never commits.
        db::query!(
            "SET LOCAL ROLE opencash_owner;
             ALTER TABLE rgs_codes NO FORCE ROW LEVEL SECURITY;
             INSERT INTO rgs_codes
             SELECT '3.10', code, parent, level, debit_credit, omslagcode, bookable, description FROM rgs_codes WHERE version = '3.9';
             SET LOCAL ROLE opencash"
        )
        .unprepared()
        .await?;
        let lustrum = account("0510").await?;
        db::query!("UPDATE accounts SET rgs_version = '3.10' WHERE id = {lustrum}")
            .update()
            .await?;

        let reversal = JournalEntry::reverse(&pen, SOURCE, original.id, ON, "Correctie".to_owned()).await?;
        let later = JournalEntry::post(&pen, SOURCE, reserve(Side::Credit, 1_000, "BEivBerBerTad").await?).await?;
        check_now().await?;

        let version = async |entry| -> laravel::Result<_> { Ok(lines_of(entry).await?.remove(0).rgs_version) };
        assert_eq!(version(reversal.id).await?.as_deref(), Some("3.9"));
        assert_eq!(version(later.id).await?.as_deref(), Some("3.10"));

        Ok(())
    })
    .await
}
