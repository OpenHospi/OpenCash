// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use app::encryption;
use app::models::{
    Account, AccountChange, AccountId, AuditAction, AuditRecord, Boekjaar, Grant, JournalEntry, JournalEntryId,
    JournalLine, Kostenplaats, Length, NewEntry, NewLine, PostingError, Role, RoleKind, User, VerenigingId,
};
use laravel::db;
use laravel::model::create;
use laravel::task;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use laravel::validation::Sometimes;
use opencash_money::{Amount, Side, Signed};
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;

use super::verenigingen::{assert_forbidden, borrowed_database, member, vereniging, with_committed_rows};

/// A day in the first boekjaar, which runs from 2026-09-01 to 2027-08-31.
const ON: Date = date(2026, 10, 1);
const SOURCE: &str = "journal-test";

fn line(account: AccountId, side: Side, cents: i64) -> NewLine {
    NewLine {
        account,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats: None,
        btw_code: None,
    }
}

async fn account(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

/// Pays `cents` of zaalhuur (4000, a result account) from the kas (1000).
async fn zaalhuur(on: Date, cents: i64) -> laravel::Result<NewEntry> {
    let lines = vec![
        line(account("4000").await?, Side::Debit, cents),
        line(account("1000").await?, Side::Credit, cents),
    ];

    Ok(NewEntry::new(on, "Zaalhuur borrel".to_owned(), lines)?)
}

async fn lines_of(entry: JournalEntryId) -> laravel::Result<Vec<JournalLine>> {
    JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry))
        .order_by(JournalLine::id)
        .get()
        .await
}

async fn count(table: &str) -> laravel::Result<u64> {
    db::table(table).count().await
}

/// Returns the date of a refusal for want of an open boekjaar.
fn closed_on<T: std::fmt::Debug>(result: laravel::Result<T>) -> Date {
    let error = result.unwrap_err();
    assert_eq!(error.status(), 422, "{error}");
    match error.downcast_ref::<PostingError>() {
        Some(PostingError::NoOpenBoekjaar(on)) => *on,
        other => panic!("not refused for want of an open boekjaar: {other:?}"),
    }
}

/// Inserts an entry and its lines straight into the tables, past the domain type.
async fn insert_raw(pen: &User, line_count: i32, amounts: &[(AccountId, i64)]) -> laravel::Result<JournalEntryId> {
    let (user, description) = (pen.id, vec![1_u8; 30]);
    let id = db::query!(
        "INSERT INTO journal_entries (booked_on, description, posted_by, line_count)
         VALUES ('2026-10-01', {description}, {user}, {line_count}) RETURNING id"
    )
    .scalar::<JournalEntryId>()
    .await?
    .or_abort(500)?;
    for &(account, amount) in amounts {
        add_raw_line(id, account, amount).await?;
    }

    Ok(id)
}

async fn add_raw_line(entry: JournalEntryId, account: AccountId, amount: i64) -> laravel::Result<()> {
    db::query!("INSERT INTO journal_lines (journal_entry_id, account_id, amount) VALUES ({entry}, {account}, {amount})")
        .insert()
        .await
        .map(drop)
}

/// Runs the deferred checks now: a test's transaction never commits.
async fn check_now() -> laravel::Result<()> {
    db::query!("SET CONSTRAINTS ALL IMMEDIATE").statement().await.map(drop)
}

#[laravel::test]
async fn posts_a_balanced_entry_with_its_lines(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let (zaal, kas, bank) = (account("4000").await?, account("1000").await?, account("1100").await?);
        let feest = Kostenplaats::add(a, 200, "Feest").await?.id;
        let algemeen = Kostenplaats::query()
            .filter(Kostenplaats::standard.eq(true))
            .first_or_fail()
            .await?;
        assert_eq!(algemeen.decrypt_name().await?, "Algemeen");
        let lines = vec![
            NewLine {
                kostenplaats: Some(feest),
                btw_code: Some("1a".to_owned()),
                ..line(zaal, Side::Debit, 6_000)
            },
            line(zaal, Side::Debit, 4_000),
            line(kas, Side::Credit, 2_500),
            line(bank, Side::Credit, 7_500),
        ];
        let entry = NewEntry::new(ON, "Zaalhuur borrel".to_owned(), lines)?;
        let posted = JournalEntry::post(&pen, SOURCE, entry).await?;
        check_now().await?;

        let boekjaar = Boekjaar::query().first_or_fail().await?;
        assert_eq!(
            (posted.number, posted.boekjaar_id, posted.booked_on, posted.posted_by),
            (1, boekjaar.id, ON, pen.id)
        );
        let stored: Vec<_> = lines_of(posted.id)
            .await?
            .into_iter()
            .map(|l| (l.account_id, l.amount, l.kostenplaats_id, l.btw_code))
            .collect();
        assert_eq!(
            stored,
            [
                (zaal, 6_000, Some(feest), Some("1a".to_owned())),
                (zaal, 4_000, Some(algemeen.id), None),
                (kas, -2_500, None, None),
                (bank, -7_500, None, None),
            ],
            "debit positive, credit negative; a result line without a kostenplaats gets Algemeen"
        );

        let record = format!("journal_entries/{}/description", posted.id);
        let description = encryption::decrypt(a, &record, &posted.description).await?;
        assert_eq!(description, b"Zaalhuur borrel");
        assert!(!posted.description.windows(8).any(|w| w == b"Zaalhuur"));

        Ok(())
    })
    .await
}

#[test]
fn the_domain_refuses_an_entry_that_does_not_balance() {
    let [one, two]: [AccountId; 2] = ["1", "2"].map(|id| id.parse().expect("an id"));
    let new = |description: &str, lines: Vec<NewLine>| NewEntry::new(ON, description.to_owned(), lines);
    let refusal = |result: Result<NewEntry, PostingError>| result.unwrap_err().to_string();

    assert_eq!(
        refusal(new("x", vec![line(one, Side::Debit, 100), line(two, Side::Credit, 99)])),
        "the debits and credits differ by 1 cents"
    );
    assert_eq!(
        refusal(new("x", vec![line(one, Side::Credit, 100)])),
        "the debits and credits differ by -100 cents"
    );
    assert_eq!(refusal(new("x", vec![])), "an entry needs lines, each with an amount");
    assert_eq!(
        refusal(new("x", vec![line(one, Side::Debit, 0), line(two, Side::Credit, 0)])),
        "an entry needs lines, each with an amount"
    );
    assert_eq!(
        refusal(new(" ", vec![line(one, Side::Debit, 1), line(two, Side::Credit, 1)])),
        "an entry needs a description"
    );
    assert_eq!(
        refusal(new(
            "x",
            vec![line(one, Side::Debit, i64::MAX), line(one, Side::Debit, 1)]
        )),
        "the amounts are too large to add up"
    );
    assert!(new("x", vec![line(one, Side::Debit, 1), line(two, Side::Credit, 1)]).is_ok());
}

#[laravel::test]
async fn the_database_refuses_an_entry_that_does_not_balance(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (zaal, kas) = a
        .scope(async || Ok((account("4000").await?, account("1000").await?)))
        .await?;
    let posted = a
        .scope(async || JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await)
        .await?;

    for (name, line_count, amounts) in [
        ("unbalanced", 2, vec![(zaal, 1_000), (kas, -999)]),
        ("a line short of its count", 3, vec![(zaal, 1_000), (kas, -1_000)]),
        ("no lines", 2, vec![]),
    ] {
        let refused = a
            .scope(async || {
                insert_raw(&pen, line_count, &amounts).await?;
                check_now().await
            })
            .await;
        assert!(db::is_check_violation(&refused.unwrap_err()), "{name}");
    }
    let joined = a
        .scope(async || {
            add_raw_line(posted.id, zaal, 500).await?;
            add_raw_line(posted.id, kas, -500).await?;
            check_now().await
        })
        .await;
    assert!(
        db::is_check_violation(&joined.unwrap_err()),
        "a balanced pair of lines cannot join a posted entry"
    );

    a.scope(async || {
        assert_eq!((count("journal_entries").await?, count("journal_lines").await?), (1, 2));
        insert_raw(&pen, 2, &[(zaal, 1_000), (kas, -1_000)]).await?;
        check_now().await
    })
    .await
}

/// The other tests run in one open transaction; this one commits, so the check runs at commit.
#[laravel::test(app = with_committed_rows)]
async fn the_database_refuses_an_unbalanced_entry_at_commit(app: Application) -> laravel::Result<()> {
    let (credentials, database) = borrowed_database(&app).await?;
    let pooled = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DATABASE_URL", format!("postgres://{credentials}@{database}"))])
        .create();
    let a: VerenigingId = "1".parse().expect("an id");

    let checked: laravel::Result<()> = pooled
        .scope(async || {
            let counts = async || {
                a.scope(async || Ok((count("journal_entries").await?, count("journal_lines").await?)))
                    .await
            };
            let before = counts().await?;
            let refused = a
                .scope(async || {
                    let pen = User::query().first_or_fail().await?;
                    insert_raw(
                        &pen,
                        2,
                        &[(account("4000").await?, 1_000), (account("1000").await?, -1)],
                    )
                    .await
                })
                .await;
            let refused = refused.unwrap_err();
            assert!(db::is_check_violation(&refused), "{refused}");
            assert!(refused.to_string().contains("does not balance"), "{refused}");
            assert_eq!(counts().await?, before, "nothing of the refused entry is stored");

            a.scope(async || {
                let pen = User::query().first_or_fail().await?;
                JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await
            })
            .await?;
            assert_eq!(counts().await?, (before.0 + 1, before.1 + 2));

            Ok(())
        })
        .await;

    checked
}

/// Four writers commit at once; the boekjaar lock queues them into gapless numbers.
#[laravel::test(app = with_committed_rows)]
async fn concurrent_posts_take_gapless_numbers(app: Application) -> laravel::Result<()> {
    let (credentials, database) = borrowed_database(&app).await?;
    let pooled = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DATABASE_URL", format!("postgres://{credentials}@{database}")),
            ("DB_MAX_CONNECTIONS", "4".to_owned()),
        ])
        .create();
    let a: VerenigingId = "1".parse().expect("an id");

    let posted: laravel::Result<()> = pooled
        .scope(async || {
            let post = async |cents| {
                a.scope(async || {
                    let pen = User::query().first_or_fail().await?;
                    let posted = JournalEntry::post(&pen, SOURCE, zaalhuur(ON, cents).await?).await?;
                    db::query!("SELECT pg_sleep(0.2)").statement().await?;

                    Ok(posted.number)
                })
                .await
            };
            let numbers = task::try_join!(post(100), post(200), post(300), post(400))?;
            let mut numbers = [numbers.0, numbers.1, numbers.2, numbers.3];
            numbers.sort_unstable();
            assert_eq!(numbers, [0, 1, 2, 3].map(|n| numbers[0] + n));

            let gapless = a
                .scope(async || {
                    db::query!("SELECT bool_and(n = c) FROM (SELECT max(number) AS n, count(*) AS c FROM journal_entries GROUP BY boekjaar_id) per_boekjaar")
                        .scalar::<Option<bool>>()
                        .await
                })
                .await?;
            assert_eq!(gapless.flatten(), Some(true));

            Ok(())
        })
        .await;

    posted
}

#[laravel::test]
async fn posted_entries_and_lines_never_change(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await?;
        check_now().await
    })
    .await?;

    for statement in [
        "UPDATE journal_entries SET booked_on = booked_on + 1",
        "DELETE FROM journal_entries",
        "TRUNCATE journal_entries CASCADE",
        "UPDATE journal_lines SET amount = amount * 2",
        "UPDATE journal_lines SET kostenplaats_id = NULL",
        "DELETE FROM journal_lines",
        "TRUNCATE journal_lines",
    ] {
        let refused = a
            .scope(async || db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await)
            .await;
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains("never change"), "{statement}: {refused}");
    }
    a.scope(async || {
        assert_eq!((count("journal_entries").await?, count("journal_lines").await?), (1, 2));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_reversal_mirrors_the_original_and_names_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let feest = Kostenplaats::add(a, 200, "Feest").await?.id;
        let entry = NewEntry::new(
            ON,
            "Zaalhuur".to_owned(),
            vec![
                NewLine {
                    kostenplaats: Some(feest),
                    btw_code: Some("1a".to_owned()),
                    ..line(account("4000").await?, Side::Debit, 1_234)
                },
                line(account("1000").await?, Side::Credit, 1_234),
            ],
        )?;
        let original = JournalEntry::post(&pen, SOURCE, entry).await?;
        let reversal = JournalEntry::reverse(
            &pen,
            SOURCE,
            original.id,
            date(2026, 11, 2),
            "Correctie zaalhuur".to_owned(),
        )
        .await?;
        check_now().await?;

        assert_eq!((reversal.reverses, reversal.number), (Some(original.id), 2));
        let mirrored: Vec<_> = lines_of(original.id)
            .await?
            .into_iter()
            .map(|l| (l.account_id, -l.amount, l.kostenplaats_id, l.btw_code))
            .collect();
        let reversed: Vec<_> = lines_of(reversal.id)
            .await?
            .into_iter()
            .map(|l| (l.account_id, l.amount, l.kostenplaats_id, l.btw_code))
            .collect();
        assert_eq!(reversed, mirrored);
        assert_eq!(
            JournalEntry::reverse(&pen, SOURCE, "999999".parse().expect("an id"), ON, "x".to_owned())
                .await
                .unwrap_err()
                .status(),
            404
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_closed_boekjaar_takes_no_entries(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let first = a.scope(async || Boekjaar::query().first_or_fail().await).await?.id;
    let post = async |on: Date| {
        a.scope(async || JournalEntry::post(&pen, SOURCE, zaalhuur(on, 1_000).await?).await)
            .await
    };

    for outside in [date(2026, 8, 31), date(2027, 9, 1)] {
        assert_eq!(closed_on(post(outside).await), outside);
    }
    let posted = post(ON).await?;
    a.scope(async || Boekjaar::close(&pen, first).await).await?;
    for on in [date(2026, 9, 1), ON, date(2027, 8, 31)] {
        closed_on(post(on).await);
    }
    let reversed = a
        .scope(async || JournalEntry::reverse(&pen, SOURCE, posted.id, ON, "Correctie".to_owned()).await)
        .await;
    closed_on(reversed);
    a.scope(async || Boekjaar::vaststellen(&pen, first, date(2027, 10, 1)).await)
        .await?;
    closed_on(post(ON).await);

    a.scope(async || {
        let next = Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        let corrected =
            JournalEntry::reverse(&pen, SOURCE, posted.id, date(2027, 9, 1), "Correctie".to_owned()).await?;
        assert_eq!(
            (corrected.boekjaar_id, corrected.number),
            (next.id, 1),
            "numbers start again per boekjaar"
        );
        assert_eq!(count("journal_entries").await?, 2);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_rolled_back_post_leaves_no_gap(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let post = async || JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await;

    assert_eq!(a.scope(post).await?.number, 1);
    let rolled_back = a
        .scope(async || {
            post().await?;
            Err::<(), _>(laravel::abort(500))
        })
        .await;
    assert!(rolled_back.is_err());
    assert_eq!(a.scope(post).await?.number, 2);

    Ok(())
}

#[laravel::test]
async fn a_result_line_always_carries_a_kostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    let fell_back = a
        .scope(async || {
            let bank = NewEntry::new(
                ON,
                "Overboeking".to_owned(),
                vec![
                    line(account("1000").await?, Side::Debit, 500),
                    line(account("1100").await?, Side::Credit, 500),
                ],
            )?;
            let transfer = JournalEntry::post(&pen, SOURCE, bank).await?;
            assert!(lines_of(transfer.id).await?.iter().all(|l| l.kostenplaats_id.is_none()));
            let result = JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await?;
            let algemeen = Kostenplaats::query()
                .filter(Kostenplaats::standard.eq(true))
                .first_or_fail()
                .await?;
            let kostenplaatsen = lines_of(result.id).await?.into_iter().map(|l| l.kostenplaats_id);
            assert!(
                kostenplaatsen.into_iter().any(|k| k == Some(algemeen.id)),
                "the result line falls back to Algemeen"
            );

            Ok(())
        })
        .await;
    fell_back?;

    // A vereniging has its standard kostenplaats from its first commit on; before it, inside the
    // transaction that creates the vereniging, a result line has nothing to fall back on.
    let c = db::query!("SELECT nextval('verenigingen_id_seq')")
        .scalar::<VerenigingId>()
        .await?
        .expect("a sequence has a value");
    let refused = c
        .scope(async || {
            db::query!("INSERT INTO verenigingen (id, name, slug) VALUES (current_vereniging(), 'C', 'c')")
                .insert()
                .await?;
            encryption::create_data_key(c).await?;
            let pen = User::register(c, "Pen", "pen@example.test").await?;
            create!(Role {
                user_id: pen.id,
                kind: RoleKind::Penningmeester,
                may_book: true
            })
            .await?;
            Boekjaar::open_first(date(2026, 9, 1), Length::TwelveMonths).await?;
            Account::create_default().await?;
            JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await
        })
        .await;
    let refused = refused.unwrap_err();
    assert!(db::is_check_violation(&refused), "{refused}");
    assert!(refused.to_string().contains("needs a kostenplaats"), "{refused}");

    Ok(())
}

// NOTE: owner decision 2026-12-16: a kostenplaats a line uses is never deleted, only deactivated.
#[laravel::test]
async fn a_used_kostenplaats_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let feest = a
        .scope(async || {
            let feest = Kostenplaats::add(a, 200, "Feest").await?.id;
            let lines = vec![
                NewLine {
                    kostenplaats: Some(feest),
                    ..line(account("4000").await?, Side::Debit, 1_000)
                },
                line(account("1000").await?, Side::Credit, 1_000),
            ];
            JournalEntry::post(&pen, SOURCE, NewEntry::new(ON, "Feest".to_owned(), lines)?).await?;

            Ok(feest)
        })
        .await?;

    let refused = a
        .scope(async || Kostenplaats::query().filter(Kostenplaats::id.eq(feest)).delete().await)
        .await
        .unwrap_err();
    assert!(db::is_foreign_key_violation(&refused), "{refused}");
    a.scope(async || {
        assert!(Kostenplaats::find(feest).await?.is_some());
        let unused = Kostenplaats::add(a, 300, "Gala").await?.id;
        let deleted = Kostenplaats::query()
            .filter(Kostenplaats::id.eq(unused))
            .delete()
            .await?;
        assert_eq!(deleted, 1, "an unused kostenplaats may go");

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_line_names_a_kostenplaats_of_its_own_vereniging_only(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;
    let feest_b = b.scope(async || Kostenplaats::add(b, 200, "Feest").await).await?.id;
    let with = async |kostenplaats| {
        let zaal = account("4000").await?;
        let lines = vec![
            NewLine {
                kostenplaats: Some(kostenplaats),
                ..line(zaal, Side::Debit, 1)
            },
            line(account("1000").await?, Side::Credit, 1),
        ];
        JournalEntry::post(&pen_a, SOURCE, NewEntry::new(ON, "Feest".to_owned(), lines)?).await
    };

    let smuggled = a.scope(async || with(feest_b).await).await;
    assert!(db::is_foreign_key_violation(&smuggled.unwrap_err()));
    a.scope(async || {
        let feest = Kostenplaats::add(a, 200, "Feest").await?.id;
        let posted = with(feest).await?;
        assert_eq!(lines_of(posted.id).await?[0].kostenplaats_id, Some(feest));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_who_may_book_posts_and_reverses(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let posted = JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await?;
        for (name, grant) in [
            ("bestuurslid", Grant::Bestuur),
            ("kascommissie", Grant::Kascommissie { appointed_on: ON }),
            ("aspirant", Grant::AspirantPenningmeester),
        ] {
            let holder = member(name).await?;
            Role::grant(&pen, holder.id, grant).await?;
            assert_forbidden(JournalEntry::post(&holder, SOURCE, zaalhuur(ON, 1_000).await?).await);
            assert_forbidden(JournalEntry::reverse(&holder, SOURCE, posted.id, ON, "x".to_owned()).await);
        }
        assert_forbidden(JournalEntry::post(&member("nobody").await?, SOURCE, zaalhuur(ON, 1).await?).await);

        let bestuurslid = User::query()
            .filter(User::id.ne(pen.id))
            .order_by(User::id)
            .first_or_fail()
            .await?;
        Role::set_may_book(&pen, bestuurslid.id, true).await?;
        JournalEntry::post(&bestuurslid, SOURCE, zaalhuur(ON, 1_000).await?).await?;
        assert_eq!(count("journal_entries").await?, 2);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_vereniging_cannot_post_into_or_read_another(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (kas_b, posted_b) = b
        .scope(async || {
            let posted = JournalEntry::post(&pen_b, SOURCE, zaalhuur(ON, 1_000).await?).await?;

            Ok((account("1000").await?, posted.id))
        })
        .await?;
    let algemeen_b = b.scope(async || Kostenplaats::query().first_or_fail().await).await?.id;

    a.scope(async || {
        assert!(JournalEntry::find(posted_b).await?.is_none());
        assert_eq!(count("journal_lines").await?, 0);
        assert_eq!(
            JournalEntry::reverse(&pen_a, SOURCE, posted_b, ON, "x".to_owned())
                .await
                .unwrap_err()
                .status(),
            404
        );
        assert_forbidden(JournalEntry::post(&pen_b, SOURCE, zaalhuur(ON, 1).await?).await);

        Ok(())
    })
    .await?;
    let zaal_a = a.scope(async || account("4000").await).await?;
    for lines in [
        vec![line(zaal_a, Side::Debit, 1), line(kas_b, Side::Credit, 1)],
        vec![
            NewLine {
                kostenplaats: Some(algemeen_b),
                ..line(zaal_a, Side::Debit, 1)
            },
            line(zaal_a, Side::Credit, 1),
        ],
    ] {
        let smuggled = a
            .scope(async || JournalEntry::post(&pen_a, SOURCE, NewEntry::new(ON, "x".to_owned(), lines)?).await)
            .await;
        assert!(db::is_foreign_key_violation(&smuggled.unwrap_err()));
    }

    Ok(())
}

#[laravel::test]
async fn posting_and_reversing_write_an_audit_record_with_their_source(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    let (posted, reversal) = a
        .scope(async || {
            let posted = JournalEntry::post(&pen, "request-1", zaalhuur(ON, 1_000).await?).await?;
            let reversal = JournalEntry::reverse(&pen, "request-2", posted.id, ON, "Correctie".to_owned()).await?;

            Ok((posted.id, reversal.id))
        })
        .await?;

    let records = a
        .scope(async || AuditRecord::query().order_by(AuditRecord::id.asc()).get().await)
        .await?;
    let records: Vec<_> = records
        .into_iter()
        .map(|r| (r.actor_id, r.action, r.subject_id, r.source))
        .collect();
    assert_eq!(
        records,
        [
            (
                None,
                AuditAction::RoleGranted,
                records[0].2,
                Some("vereniging:create".to_owned())
            ),
            (
                Some(pen.id),
                AuditAction::JournalEntryPosted,
                posted.into(),
                Some("request-1".to_owned())
            ),
            (
                Some(pen.id),
                AuditAction::JournalEntryReversed,
                reversal.into(),
                Some("request-2".to_owned())
            ),
        ]
    );
    app.command_args(["audit:verify", &a.to_string()])
        .await
        .assert_successful();

    Ok(())
}

/// Random entries: lines on four accounts, and whether to add the line that balances them.
fn random_lines() -> impl Strategy<Value = (Vec<(usize, i64)>, usize, bool)> {
    let cents = prop_oneof![-1_000_000_000_i64..=-1, 1..=1_000_000_000_i64];

    (
        prop::collection::vec((0..4_usize, cents), 1..6),
        0..4_usize,
        any::<bool>(),
    )
}

/// Turns random lines into lines of `accounts`, with the balancing line when `balance` asks.
fn new_lines(accounts: &[AccountId; 4], (lines, last, balance): &(Vec<(usize, i64)>, usize, bool)) -> Vec<NewLine> {
    let mut lines = lines.clone();
    let total: i64 = lines.iter().map(|(_, cents)| cents).sum();
    if *balance && total != 0 {
        lines.push((*last, -total));
    }
    lines
        .into_iter()
        .map(|(at, cents)| {
            let side = if cents > 0 { Side::Debit } else { Side::Credit };
            line(accounts[at], side, cents.abs())
        })
        .collect()
}

proptest! {
    #[test]
    fn an_entry_is_accepted_exactly_when_it_balances(lines in random_lines()) {
        let accounts = ["1", "2", "3", "4"].map(|id| id.parse().expect("an id"));
        let lines = new_lines(&accounts, &lines);
        let total: i64 = lines.iter().map(|l| l.booking.cents().get()).sum();

        prop_assert_eq!(NewEntry::new(ON, "x".to_owned(), lines).is_ok(), total == 0);
    }
}

/// Posts random entries and reads the trial balance back from the database.
#[laravel::test]
async fn the_trial_balance_always_sums_to_zero(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut runner = TestRunner::default();

    a.scope(async || {
        let accounts = [
            account("1000").await?,
            account("1100").await?,
            account("4000").await?,
            account("4010").await?,
        ];
        let mut expected = HashMap::<AccountId, i64>::new();
        for _ in 0..32 {
            let sample = random_lines().new_tree(&mut runner).expect("a sample").current();
            let lines = new_lines(&accounts, &sample);
            let Ok(entry) = NewEntry::new(ON, "Willekeurig".to_owned(), lines.clone()) else {
                assert!(!sample.2, "a balanced entry is accepted");
                continue;
            };
            JournalEntry::post(&pen, SOURCE, entry).await?;
            for l in &lines {
                *expected.entry(l.account).or_default() += l.booking.cents().get();
            }
        }
        check_now().await?;

        let trial = db::query!("SELECT account_id, sum(amount)::bigint FROM journal_lines GROUP BY account_id")
            .select_as::<(AccountId, i64)>()
            .await?;
        let trial: HashMap<_, _> = trial.into_iter().filter(|(_, total)| *total != 0).collect();
        expected.retain(|_, total| *total != 0);
        assert_eq!(trial, expected);
        assert_eq!(trial.values().sum::<i64>(), 0);

        Ok(())
    })
    .await
}

/// Changes the account numbered `number` as the penningmeester.
async fn change_account(pen: &User, number: &str, change: AccountChange) -> laravel::Result<()> {
    let mut account = Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?;
    Account::change(pen, &mut account, change).await
}

fn disable() -> AccountChange {
    AccountChange {
        enabled: Sometimes::Present(false),
        ..AccountChange::default()
    }
}

fn move_to(rgs_code: &str) -> AccountChange {
    AccountChange {
        rgs_code: Sometimes::Present(rgs_code.to_owned()),
        ..AccountChange::default()
    }
}

fn refused_with(result: laravel::Result<()>, message: &str) {
    let error = result.unwrap_err().to_string();
    assert!(error.contains(message), "{error}");
}

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: postings stay readable on their account.
#[laravel::test]
async fn an_account_with_postings_is_never_deleted(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await)
        .await?;

    let deleted = a
        .scope(async || Account::query().filter(Account::number.eq("4000")).delete().await)
        .await
        .map(drop);
    refused_with(deleted, "has postings and is never deleted");
    let kept = a
        .scope(async || Account::query().filter(Account::number.eq("4000")).exists().await)
        .await?;
    assert!(kept);

    Ok(())
}

#[laravel::test]
async fn an_account_with_postings_keeps_its_side(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        // Without postings the penningmeester moves an account freely.
        change_account(&pen, "4010", move_to("BLimKasKas")).await?;
        change_account(&pen, "4010", move_to("WBedKanDru")).await?;
        JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await
    })
    .await?;

    for (number, rgs_code, side) in [("4000", "BLimKasKas", "W"), ("1000", "WBedKanDru", "B")] {
        let moved = a
            .scope(async || change_account(&pen, number, move_to(rgs_code)).await)
            .await;
        refused_with(moved, &format!("has postings and stays on the {side} side"));
    }
    a.scope(async || change_account(&pen, "4000", move_to("WBedKanDru")).await)
        .await
}

// NOTE: no specification governs this: our own design. A merge is a transfer entry, so the
// postings stay on the account they were made on.
#[laravel::test]
async fn an_account_is_disabled_only_without_a_balance_in_an_open_boekjaar(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await)
        .await?;
    let disabled = a.scope(async || change_account(&pen, "4000", disable()).await).await;
    refused_with(disabled, "has a balance in an open boekjaar");

    a.scope(async || {
        // Merging 4000 into 4010: one entry moves the balance, then 4000 is disabled.
        let merge = NewEntry::new(
            ON,
            "Samenvoegen 4000 in 4010".to_owned(),
            vec![
                line(account("4010").await?, Side::Debit, 1_000),
                line(account("4000").await?, Side::Credit, 1_000),
            ],
        )?;
        JournalEntry::post(&pen, SOURCE, merge).await?;
        change_account(&pen, "4000", disable()).await?;
        assert_eq!(lines_of_account("4000").await?, 2, "the postings stay on 4000");

        let first = Boekjaar::query().first_or_fail().await?.id;
        Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        Boekjaar::close(&pen, first).await
    })
    .await?;

    // A balans account carries its balance into the next boekjaar; a result account does not.
    let disabled = a.scope(async || change_account(&pen, "1000", disable()).await).await;
    refused_with(disabled, "has a balance in an open boekjaar");
    a.scope(async || change_account(&pen, "4010", disable()).await).await
}

async fn lines_of_account(number: &str) -> laravel::Result<u64> {
    let account = account(number).await?;
    JournalLine::query()
        .filter(JournalLine::account_id.eq(account))
        .count()
        .await
}

// NOTE: BW 2:374 lid 1, second sentence: a voorziening may spread the costs of groot onderhoud
// over the boekjaren before it; 0600 and 4710 are off by default and one change turns them on.
#[laravel::test]
async fn the_voorziening_groot_onderhoud_can_be_enabled(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let enable = || AccountChange {
            enabled: Sometimes::Present(true),
            ..AccountChange::default()
        };
        for number in ["0600", "4710"] {
            let account = Account::query()
                .filter(Account::number.eq(number))
                .first_or_fail()
                .await?;
            assert!(!account.enabled, "{number} starts off");
            change_account(&pen, number, enable()).await?;
        }
        let dotatie = NewEntry::new(
            ON,
            "Dotatie groot onderhoud".to_owned(),
            vec![
                line(account("4710").await?, Side::Debit, 50_000),
                line(account("0600").await?, Side::Credit, 50_000),
            ],
        )?;
        JournalEntry::post(&pen, SOURCE, dotatie).await?;
        assert_eq!(lines_of_account("0600").await?, 1);

        Ok(())
    })
    .await
}
