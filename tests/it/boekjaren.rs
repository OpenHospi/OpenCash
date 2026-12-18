// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{
    Aangifteperiode, Aangifteschema, Account, AccountChange, AuditAction, AuditRecord, Boekjaar, BoekjaarId,
    BoekjaarState, Grant, JournalEntry, Length, NewEntry, NewLine, ReopenedMail, ReopenedNotice, Reopening, User,
    Vereniging, VerenigingId,
};
use laravel::testing::{TestRequest, TestResponse};
use opencash_money::{Amount, Side, Signed};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::db;
use laravel::http::client;

use crate::database::{unique_id, with_own_database};
use crate::verenigingen::{accepted, give_role};
use laravel::mail;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use laravel::validation::Sometimes;

/// Creates a vereniging whose first boekjaar starts on `start`, and returns its penningmeester.
async fn vereniging(app: &Application, args: &[&str]) -> laravel::Result<(VerenigingId, User)> {
    // Each vereniging of a test needs its own sign-in link.
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let slug = format!("v-{}", COUNT.fetch_add(1, Ordering::Relaxed));
    let mut command = vec!["vereniging:create", "V", "Pen", "pen@example.test", "--slug", &slug];
    command.extend_from_slice(args);
    app.command_args(command).await.assert_successful();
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

async fn member(pen: &User, name: &str, grant: Grant) -> laravel::Result<User> {
    let user = User::register(pen.vereniging_id, name, &format!("{name}@example.test")).await?;
    give_role(pen, user.id, grant).await?;

    Ok(user)
}

async fn boekjaren() -> laravel::Result<Vec<(Date, Date)>> {
    Ok(Boekjaar::query()
        .order_by(Boekjaar::starts_on)
        .get()
        .await?
        .into_iter()
        .map(|boekjaar| (boekjaar.starts_on, boekjaar.ends_on))
        .collect())
}

/// Lists the btw tijdvakken of the current vereniging that overlap `from..=to`, as `first..last`.
async fn tijdvakken(from: Date, to: Date) -> laravel::Result<String> {
    Ok(db::query!(
        "SELECT string_agg(lower(t) || '..' || (upper(t) - 1), ' ' ORDER BY t)
         FROM btw_tijdvakken({from}, {to}) t"
    )
    .scalar::<String>()
    .await?
    .expect("a boekjaar has tijdvakken"))
}

fn status<T: std::fmt::Debug>(result: laravel::Result<T>) -> u16 {
    result.unwrap_err().status().as_u16()
}

// NOTE: BW 2:10a: the statuten set the boekjaar, so setup asks its start and assumes none.
#[laravel::test]
async fn setup_needs_the_start_of_the_boekjaar(app: Application) -> laravel::Result<()> {
    app.command_args(["vereniging:create", "V", "Pen", "pen@example.test"])
        .await
        .assert_failed();

    let (a, _) = vereniging(&app, &["2026-09-01"]).await?;
    let (b, _) = vereniging(&app, &["2027-01-01"]).await?;
    assert_eq!(a.scope(boekjaren).await?, [(date(2026, 9, 1), date(2027, 8, 31))]);
    assert_eq!(b.scope(boekjaren).await?, [(date(2027, 1, 1), date(2027, 12, 31))]);

    Ok(())
}

#[laravel::test]
async fn twelve_months_end_the_day_before_the_same_day_a_year_later(app: Application) -> laravel::Result<()> {
    for (start, end) in [
        (date(2027, 3, 1), date(2028, 2, 29)),
        (date(2028, 3, 1), date(2029, 2, 28)),
        (date(2027, 2, 1), date(2028, 1, 31)),
        (date(2028, 2, 1), date(2029, 1, 31)),
    ] {
        let (id, _) = vereniging(&app, &[&start.to_string()]).await?;
        assert_eq!(id.scope(boekjaren).await?, [(start, end)], "{start}");
    }

    Ok(())
}

// NOTE: ODB OB aangifte rules 1029331 and 1029337: a btw tijdvak runs from the 1st to the last
// day of a month, so setup refuses a first boekjaar that does not end with a month or a next one
// that would not start on the 1st (#276). Each refusal comes after the key was made, so the person
// who ran it deletes that key with a one-off token, and no key stays behind.
#[laravel::test]
async fn setup_refuses_a_boekjaar_out_of_month_and_leaves_no_key(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "setup_refuses_a_boekjaar_out_of_month", 1, &[], async |own| {
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        let bao = own.config().section::<app::config::services::OpenBao>().clone();
        for (failed, args) in (start + 1..).zip([
            vec!["2027-02-28"],
            vec!["2026-11-14"],
            vec!["2026-11-01", "--first-ends-on", "2027-08-15"],
            vec!["2026-11-14", "--first-ends-on", "2027-08-15"],
        ]) {
            let mut command = vec!["vereniging:create", "V", "Pen", "pen@example.test"];
            command.extend_from_slice(&args);
            own.command_args(command)
                .expects_password(
                    format!("The one-off OpenBao token that may delete the key `vereniging-{failed}`"),
                    &bao.token,
                )
                .await
                .assert_failed();
            let key = client::get(format!("{}/v1/transit/keys/vereniging-{failed}", bao.address))
                .token(&bao.token)
                .await?;
            assert_eq!(key.status().as_u16(), 404, "{args:?} leaves no key behind");
        }

        Ok(())
    })
    .await
}

// NOTE: ODB OB aangifte rules 1029331 and 1029337 (#276), as above.
#[laravel::test]
async fn a_later_boekjaar_starts_on_the_first_of_a_month(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let short = a
        .scope(async || {
            Boekjaar::open_next(
                &pen,
                Length::Until {
                    ends_on: date(2028, 5, 20),
                    statuten_on: date(2028, 3, 3),
                },
            )
            .await
        })
        .await;
    assert!(
        db::is_check_violation(&short.unwrap_err()),
        "a transition year ends with a month"
    );
    let mid_month = a
        .scope(async || {
            create!(Boekjaar {
                starts_on: date(2027, 9, 15),
                ends_on: date(2028, 8, 31),
                statuten_on: Some(date(2027, 9, 15)),
                follows: Some(date(2027, 9, 14))
            })
            .await
        })
        .await;
    assert!(
        db::is_check_violation(&mid_month.unwrap_err()),
        "only the first boekjaar starts on another day than the 1st"
    );

    Ok(())
}

#[laravel::test]
async fn a_new_vereniging_may_start_with_a_shorter_or_longer_year(app: Application) -> laravel::Result<()> {
    // NOTE: BW 2:10a: the first boekjaar may start on the founding day (#276).
    for (founded, end) in [
        (date(2026, 11, 1), date(2027, 8, 31)),
        (date(2026, 3, 1), date(2027, 8, 31)),
        (date(2026, 11, 14), date(2027, 8, 31)),
        (date(2027, 3, 15), date(2027, 12, 31)),
    ] {
        let (id, _) = vereniging(&app, &[&founded.to_string(), "--first-ends-on", &end.to_string()]).await?;
        let first = id.scope(async || Boekjaar::query().first_or_fail().await).await?;
        assert_eq!(
            (first.starts_on, first.ends_on, first.statuten_on),
            (founded, end, Some(founded))
        );
    }

    Ok(())
}

#[laravel::test]
async fn a_boekjaar_follows_the_one_before(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;

    a.scope(async || {
        Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        // A statuten change on 2028-05-20 moves the boekjaar to the calendar year.
        let transition = Boekjaar::open_next(
            &pen,
            Length::Until {
                ends_on: date(2028, 12, 31),
                statuten_on: date(2028, 5, 20),
            },
        )
        .await?;
        assert_eq!(transition.follows, Some(date(2028, 8, 31)));
        Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        assert_eq!(
            boekjaren().await?,
            [
                (date(2026, 9, 1), date(2027, 8, 31)),
                (date(2027, 9, 1), date(2028, 8, 31)),
                (date(2028, 9, 1), date(2028, 12, 31)),
                (date(2029, 1, 1), date(2029, 12, 31)),
            ]
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_database_refuses_a_boekjaar_out_of_line(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, &["2026-09-01"]).await?;

    for (starts_on, ends_on, statuten_on, follows) in [
        // Not twelve months, and no founding or statuten change.
        (date(2027, 9, 1), date(2028, 6, 30), None, Some(date(2027, 8, 31))),
        // A gap after the one before.
        (date(2027, 9, 2), date(2028, 9, 1), None, Some(date(2027, 8, 31))),
        // An overlap.
        (date(2027, 8, 1), date(2028, 7, 31), None, Some(date(2027, 7, 31))),
        // A second first boekjaar.
        (date(2025, 9, 1), date(2026, 8, 31), None, None),
        // A boekjaar that ends before it starts.
        (
            date(2027, 9, 1),
            date(2027, 8, 1),
            Some(date(2027, 9, 1)),
            Some(date(2027, 8, 31)),
        ),
    ] {
        let refused = a
            .scope(async || {
                create!(Boekjaar {
                    starts_on,
                    ends_on,
                    statuten_on,
                    follows
                })
                .await
            })
            .await;
        assert!(refused.is_err(), "{starts_on}..{ends_on}");
    }
    assert_eq!(a.scope(boekjaren).await?.len(), 1);

    Ok(())
}

// NOTE: Uitvoeringsregeling AWR 1994 art. 25 lid 1 and 2: calendar quarters, or boekjaarkwartalen
// for a boekjaar of twelve months that is not the calendar year; no source cuts one at its end.
#[laravel::test]
async fn btw_tijdvakken_default_to_art_25_and_cross_the_boekjaar_end(app: Application) -> laravel::Result<()> {
    for (args, expected) in [
        (
            vec!["2027-09-01"],
            "2027-09-01..2027-11-30 2027-12-01..2028-02-29 2028-03-01..2028-05-31 2028-06-01..2028-08-31",
        ),
        (
            vec!["2027-01-01"],
            "2027-01-01..2027-03-31 2027-04-01..2027-06-30 2027-07-01..2027-09-30 2027-10-01..2027-12-31",
        ),
        // A short first boekjaar: calendar quarters from the one that holds its first day, the
        // last one past its end.
        (
            vec!["2026-11-01", "--first-ends-on", "2027-08-31"],
            "2026-10-01..2026-12-31 2027-01-01..2027-03-31 2027-04-01..2027-06-30 2027-07-01..2027-09-30",
        ),
        // A long first boekjaar.
        (
            vec!["2026-03-01", "--first-ends-on", "2027-08-31"],
            "2026-01-01..2026-03-31 2026-04-01..2026-06-30 2026-07-01..2026-09-30 2026-10-01..2026-12-31 \
             2027-01-01..2027-03-31 2027-04-01..2027-06-30 2027-07-01..2027-09-30",
        ),
        // A first boekjaar from the founding day: never a tijdvak that starts on that day.
        (
            vec!["2027-03-15", "--first-ends-on", "2027-12-31"],
            "2027-01-01..2027-03-31 2027-04-01..2027-06-30 2027-07-01..2027-09-30 2027-10-01..2027-12-31",
        ),
    ] {
        let (id, _) = vereniging(&app, &args).await?;
        let found = id
            .scope(async || {
                let boekjaar = Boekjaar::query().first_or_fail().await?;
                tijdvakken(boekjaar.starts_on, boekjaar.ends_on).await
            })
            .await?;
        assert_eq!(found, expected, "{args:?}");
    }

    Ok(())
}

// NOTE: Uitvoeringsregeling AWR 1994 art. 25 lid 1: a first boekjaar from the founding day files
// per calendar month from the month that holds that day (#276).
#[laravel::test]
async fn a_first_boekjaar_from_the_founding_day_files_per_calendar_month(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2027-03-15", "--first-ends-on", "2027-12-31"]).await?;

    a.scope(async || {
        Aangifteschema::set(&pen, date(2027, 3, 1), Aangifteperiode::Maand, None).await?;
        assert_eq!(
            tijdvakken(date(2027, 3, 15), date(2027, 5, 31)).await?,
            "2027-03-01..2027-03-31 2027-04-01..2027-04-30 2027-05-01..2027-05-31"
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_schema_row_changes_the_tijdvakken_from_its_ingangsdatum(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-11-01", "--first-ends-on", "2027-08-31"]).await?;
    let (b, _) = vereniging(&app, &["2026-11-01", "--first-ends-on", "2027-08-31"]).await?;

    a.scope(async || {
        Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        // The aangiftebrief moves the vereniging to boekjaarkwartalen after calendar Q3.
        Aangifteschema::set(&pen, date(2027, 10, 1), Aangifteperiode::Kwartaal, Some(9)).await?;
        assert_eq!(
            tijdvakken(date(2027, 9, 1), date(2028, 8, 31)).await?,
            "2027-07-01..2027-09-30 2027-10-01..2027-11-30 2027-12-01..2028-02-29 \
             2028-03-01..2028-05-31 2028-06-01..2028-08-31"
        );
        Aangifteschema::set(&pen, date(2028, 6, 1), Aangifteperiode::Maand, None).await?;
        assert_eq!(
            tijdvakken(date(2028, 3, 1), date(2028, 8, 31)).await?,
            "2028-03-01..2028-05-31 2028-06-01..2028-06-30 2028-07-01..2028-07-31 2028-08-01..2028-08-31"
        );
        // A row set again on the same ingangsdatum replaces it.
        Aangifteschema::set(&pen, date(2028, 6, 1), Aangifteperiode::Kwartaal, Some(3)).await?;
        assert_eq!(
            tijdvakken(date(2028, 6, 1), date(2028, 8, 31)).await?,
            "2028-06-01..2028-08-31"
        );
        assert_eq!(Aangifteschema::query().count().await?, 3);
        let audited = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::AangifteschemaChanged))
            .filter(AuditRecord::actor_id.eq(Some(pen.id)))
            .count()
            .await?;
        assert_eq!(audited, 3);

        Ok(())
    })
    .await?;

    let of_b = b
        .scope(async || tijdvakken(date(2027, 7, 1), date(2027, 12, 31)).await)
        .await?;
    assert_eq!(
        of_b, "2027-07-01..2027-09-30 2027-10-01..2027-12-31",
        "another vereniging's schema is its own"
    );

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_a_schema_row_out_of_line(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;

    for (ingangsdatum, periode, eerste_maand) in [
        (date(2027, 1, 15), Aangifteperiode::Kwartaal, Some(1)),
        (date(2027, 1, 1), Aangifteperiode::Maand, Some(1)),
        (date(2027, 1, 1), Aangifteperiode::Kwartaal, None),
        (date(2027, 1, 1), Aangifteperiode::Kwartaal, Some(13)),
        (date(2027, 1, 1), Aangifteperiode::Kwartaal, Some(0)),
    ] {
        let refused = a
            .scope(async || Aangifteschema::set(&pen, ingangsdatum, periode, eerste_maand).await)
            .await;
        assert!(
            db::is_check_violation(&refused.unwrap_err()),
            "{ingangsdatum} {periode:?} {eerste_maand:?}"
        );
    }
    assert_eq!(a.scope(async || Aangifteschema::query().count().await).await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_sets_the_aangifteschema(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let (_, pen_b) = vereniging(&app, &["2026-09-01"]).await?;

    a.scope(async || {
        for (name, grant) in [
            ("bestuurslid", Grant::Bestuur),
            (
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2027, 10, 1),
                },
            ),
            ("aspirant", Grant::AspirantPenningmeester),
        ] {
            let holder = member(&pen, name, grant).await?;
            let refused = Aangifteschema::set(&holder, date(2027, 1, 1), Aangifteperiode::Maand, None).await;
            assert_eq!(status(refused), 403, "{name}");
        }
        let refused = Aangifteschema::set(&pen_b, date(2027, 1, 1), Aangifteperiode::Maand, None).await;
        assert_eq!(status(refused), 403, "another vereniging's penningmeester");
        assert_eq!(Aangifteschema::query().count().await?, 1);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_penningmeester_closes_reopens_and_records_the_alv(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let mail = mail::fake();
    let (id, bestuurslid) = a
        .scope(async || {
            let bestuurslid = member(&pen, "bestuurslid", Grant::Bestuur).await?;
            member(
                &pen,
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2027, 10, 1),
                },
            )
            .await?;
            let id = Boekjaar::query().first_or_fail().await?.id;

            assert_eq!(
                status(Boekjaar::reopen(&pen, id, "Late bon").await),
                404,
                "an open year"
            );
            Boekjaar::close(&pen, id).await?;
            assert_eq!(Boekjaar::find_or_fail(id).await?.state, BoekjaarState::Afgesloten);
            assert_eq!(status(Boekjaar::close(&pen, id).await), 404);
            assert_eq!(status(Boekjaar::reopen(&pen, id, "  ").await), 422);
            Boekjaar::reopen(&pen, id, "Late bon van de feestcommissie").await?;
            assert_eq!(Boekjaar::find_or_fail(id).await?.state, BoekjaarState::Open);
            Boekjaar::close(&pen, id).await?;

            Ok((id, bestuurslid.person().await?.email))
        })
        .await?;
    mail.assert_sent_times::<ReopenedMail>(1);
    mail.assert_sent_where::<ReopenedMail>(|notice| {
        // NOTE: #608: who reopened which boekjaar and why shows in OpenCash, behind the link.
        notice.subject() == "Er staat iets voor je klaar in OpenCash"
            && notice.has_to("pen@example.test")
            && notice.has_to(&bestuurslid)
            && !notice.has_to("kas@example.test")
            && notice.text().is_some_and(|text| {
                text.contains("Een boekjaar is heropend")
                    && text.contains("/settings/boekjaren")
                    && !text.contains("Late bon van de feestcommissie")
                    && !text.contains("2026-09-01")
            })
    });

    let early = a
        .scope(async || Boekjaar::vaststellen(&pen, id, date(2027, 8, 31)).await)
        .await;
    assert!(
        db::is_check_violation(&early.unwrap_err()),
        "the ALV comes after the boekjaar"
    );
    a.scope(async || {
        Boekjaar::vaststellen(&pen, id, date(2027, 11, 20)).await?;
        assert_eq!(Boekjaar::find_or_fail(id).await?.state, BoekjaarState::Vastgesteld);
        assert_eq!(status(Boekjaar::reopen(&pen, id, "Te laat").await), 404);
        let actions = AuditRecord::query()
            .filter(AuditRecord::subject_id.eq(i64::from(id)))
            .filter(AuditRecord::action.is_in([
                AuditAction::BoekjaarClosed,
                AuditAction::BoekjaarReopened,
                AuditAction::BoekjaarVastgesteld,
            ]))
            .order_by(AuditRecord::id.asc())
            .get()
            .await?
            .into_iter()
            .map(|record| (record.actor_id, record.action))
            .collect::<Vec<_>>();
        assert_eq!(
            actions,
            [
                AuditAction::BoekjaarClosed,
                AuditAction::BoekjaarReopened,
                AuditAction::BoekjaarClosed,
                AuditAction::BoekjaarVastgesteld,
            ]
            .map(|action| (Some(pen.id), action)),
            "every change of state is in the audit log, refusals are not"
        );

        Ok(())
    })
    .await
}

/// Closes and reopens the first boekjaar of the penningmeester's vereniging with the queue faked,
/// and returns the job it queued.
async fn reopened(pen: &User, reason: &str) -> laravel::Result<ReopenedNotice> {
    let queue = queue::fake();
    let id = pen
        .vereniging_id
        .scope(async || {
            let id = Boekjaar::query().first_or_fail().await?.id;
            Boekjaar::close(pen, id).await?;
            Boekjaar::reopen(pen, id, reason).await?;

            Ok(id)
        })
        .await?;
    let pushed = queue.pushed::<ReopenedNotice>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    let reopening = pen
        .vereniging_id
        .scope(async || Reopening::find_or_fail(job.reopening).await)
        .await?;
    assert_eq!(
        (job.vereniging, reopening.boekjaar_id, reopening.reopened_by),
        (pen.vereniging_id, id, pen.id)
    );

    Ok(ReopenedNotice { ..*job })
}

// NOTE: a queued job carries ids only, so a data key replacement reaches every ciphertext.
#[laravel::test]
async fn the_queued_notice_holds_ids_only_and_the_reason_is_kept_encrypted(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;
    a.scope(async || member(&pen, "bestuurslid", Grant::Bestuur).await)
        .await?;
    let mail = mail::fake();
    let reason = "Late bon van de feestcommissie";
    let job = reopened(&pen, reason).await?;

    mail.assert_queued_times::<ReopenedMail>(0).assert_nothing_sent();
    let payload = format!("{job:?}");
    for plaintext in ["Pen", "pen@example.test", "bestuurslid", reason] {
        assert!(!payload.contains(plaintext), "{plaintext} in {payload}");
    }
    let reopening = a.scope(async || Reopening::find_or_fail(job.reopening).await).await?;
    assert!(
        !reopening
            .reason
            .windows(reason.len())
            .any(|window| window == reason.as_bytes()),
        "the reason is stored encrypted"
    );
    assert_eq!(reopening.decrypt_reason().await?, reason);

    app.job(job).await.assert_succeeded();
    mail.assert_sent_times::<ReopenedMail>(1);
    mail.assert_sent_where::<ReopenedMail>(|notice| {
        notice.has_to("pen@example.test")
            && notice.has_to("bestuurslid@example.test")
            && notice
                .text()
                .is_some_and(|text| !text.contains("Late bon van de feestcommissie"))
    });

    Ok(())
}

#[laravel::test]
async fn a_notice_of_one_vereniging_reads_nothing_of_another(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, &["2026-09-01"]).await?;
    let (b, pen_b) = vereniging(&app, &["2027-01-01"]).await?;
    let mail = mail::fake();
    let of_a = reopened(&pen_a, "Late bon").await?;
    let of_b = reopened(&pen_b, "Late factuur").await?;

    for (vereniging, reopening) in [(b, of_a.reopening), (a, of_b.reopening)] {
        app.job(ReopenedNotice { vereniging, reopening }).await.assert_failed();
    }
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_vastgesteld_boekjaar_is_final_in_the_database(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let moved = a
        .scope(async || update!(Boekjaar::query() { statuten_on: Some(date(2026, 5, 1)) }).await)
        .await;
    assert!(moved.is_err(), "the dates never change");
    let id = a
        .scope(async || {
            let id = Boekjaar::query().first_or_fail().await?.id;
            Boekjaar::close(&pen, id).await?;
            Boekjaar::vaststellen(&pen, id, date(2027, 11, 20)).await?;

            Ok(id)
        })
        .await?;

    let reopened = a
        .scope(async || update!(Boekjaar::query() { state: BoekjaarState::Open }).await)
        .await;
    assert!(reopened.is_err());
    assert!(a.scope(async || Boekjaar::query().delete().await).await.is_err());
    assert_eq!(
        a.scope(async || Boekjaar::find_or_fail(id).await).await?.state,
        BoekjaarState::Vastgesteld
    );

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_manages_the_boekjaar(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let (b, pen_b) = vereniging(&app, &["2026-09-01"]).await?;

    a.scope(async || {
        let id = Boekjaar::query().first_or_fail().await?.id;
        for (name, grant) in [
            ("bestuurslid", Grant::Bestuur),
            (
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2027, 10, 1),
                },
            ),
            ("aspirant", Grant::AspirantPenningmeester),
        ] {
            let holder = member(&pen, name, grant).await?;
            assert_eq!(status(Boekjaar::close(&holder, id).await), 403, "{name}");
            assert_eq!(
                status(Boekjaar::open_next(&holder, Length::TwelveMonths).await),
                403,
                "{name}"
            );
            assert_eq!(status(Boekjaar::reopen(&holder, id, "x").await), 403, "{name}");
            assert_eq!(
                status(Boekjaar::vaststellen(&holder, id, date(2027, 11, 20)).await),
                403,
                "{name}"
            );
        }
        assert_eq!(
            status(Boekjaar::close(&pen_b, id).await),
            403,
            "another vereniging's penningmeester"
        );

        Ok(())
    })
    .await?;

    let id_a = a.scope(async || Boekjaar::query().first_or_fail().await).await?.id;
    b.scope(async || {
        assert!(Vereniging::find(a).await?.is_none());
        assert!(Boekjaar::find(id_a).await?.is_none());
        assert_eq!(status(Boekjaar::close(&pen_b, id_a).await), 404);
        assert_eq!(boekjaren().await?.len(), 1);

        Ok(())
    })
    .await?;
    let state = a.scope(async || Boekjaar::find_or_fail(id_a).await).await?.state;
    assert_eq!(state, BoekjaarState::Open);

    Ok(())
}

/// Reads the RGS code a boekjaar keeps for the account numbered `number`.
async fn kept_code(boekjaar: BoekjaarId, number: &str) -> laravel::Result<Option<String>> {
    db::query!(
        "SELECT k.rgs_code FROM boekjaar_accounts k JOIN accounts a ON a.vereniging_id = k.vereniging_id AND a.id = k.account_id
         WHERE k.boekjaar_id = {boekjaar} AND a.number = {number}"
    )
    .scalar::<String>()
    .await
}

#[laravel::test]
async fn a_closed_boekjaar_keeps_the_rgs_codes_it_closed_with(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let id = a
        .scope(async || {
            let boekjaar = Boekjaar::query().first_or_fail().await?;
            assert_eq!(boekjaar.rgs_version, "3.9");
            assert_eq!(
                kept_code(boekjaar.id, "4000").await?,
                None,
                "an open boekjaar follows the account"
            );
            Boekjaar::close(&pen, boekjaar.id).await?;

            let mut zaalhuur = Account::query()
                .filter(Account::number.eq("4000"))
                .first_or_fail()
                .await?;
            let change = AccountChange {
                rgs_code: Sometimes::Present("WBedKanDru".to_owned()),
                ..AccountChange::default()
            };
            Account::change(&pen, &mut zaalhuur, change).await?;
            assert_eq!(kept_code(boekjaar.id, "4000").await?.as_deref(), Some("WBedHuiBeh"));

            Ok(boekjaar.id)
        })
        .await?;

    let updated = a
        .scope(async || {
            db::query!("UPDATE boekjaar_accounts SET rgs_code = 'WBedKanDru'")
                .update()
                .await
        })
        .await;
    let deleted = a
        .scope(async || db::query!("DELETE FROM boekjaar_accounts").delete().await)
        .await;
    for error in [updated.unwrap_err(), deleted.unwrap_err()] {
        let error = error.to_string();
        assert!(error.contains("in a closed boekjaar never changes"), "{error}");
    }

    a.scope(async || {
        Boekjaar::reopen(&pen, id, "Late bon").await?;
        assert_eq!(
            kept_code(id, "4000").await?,
            None,
            "a reopened boekjaar follows the account again"
        );

        Ok(())
    })
    .await
}

const BOEKJAREN: &str = "/settings/boekjaren";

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
        .from(BOEKJAREN)
        .await
}

/// Gives the penningmeester's vereniging a bestuurslid, an aspirant-penningmeester, a kascommissie
/// member and a member without a role, in that order.
async fn other_roles(pen: &User) -> laravel::Result<Vec<User>> {
    pen.vereniging_id
        .scope(async || {
            Ok(vec![
                member(pen, "bestuurslid", Grant::Bestuur).await?,
                member(pen, "aspirant", Grant::AspirantPenningmeester).await?,
                member(
                    pen,
                    "kas",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                )
                .await?,
                User::register(pen.vereniging_id, "lid", "lid@example.test").await?,
            ])
        })
        .await
}

async fn first_boekjaar(pen: &User) -> laravel::Result<Boekjaar> {
    pen.vereniging_id
        .scope(async || Boekjaar::query().order_by(Boekjaar::starts_on).first_or_fail().await)
        .await
}

async fn state_of(pen: &User, id: BoekjaarId) -> laravel::Result<(BoekjaarState, Option<Date>)> {
    let boekjaar = pen
        .vereniging_id
        .scope(async || Boekjaar::find_or_fail(id).await)
        .await?;

    Ok((boekjaar.state, boekjaar.vastgesteld_on))
}

/// Posts 10,00 from the bank to the kas on `on`.
async fn transfer(pen: &User, on: Date) -> laravel::Result<JournalEntry> {
    pen.vereniging_id
        .scope(async || {
            let id = async |number: &str| -> laravel::Result<_> {
                Ok(Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id)
            };
            let line = |account, side| NewLine {
                account,
                booking: Signed::new(side, Amount::new(1_000).expect("a positive amount")),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
            };
            let lines = vec![
                line(id("1000").await?, Side::Debit),
                line(id("1100").await?, Side::Credit),
            ];
            JournalEntry::post(pen, "boekjaren-test", NewEntry::new(on, "Kas".to_owned(), lines)?).await
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.5: the bestuur and the aspirant-penningmeester see the settings and
// change nothing; the kascommissie and a member without a role do not see them.
#[laravel::test]
async fn the_section_lists_the_boekjaren_to_who_sees_the_settings(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let others = other_roles(&pen).await?;

    for (user, can_edit) in [(&pen, true), (&others[0], false), (&others[1], false)] {
        as_user(app.get(BOEKJAREN), user)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Boekjaren")
            .has_count("boekjaren", 1)
            .equals("boekjaren.0.label", "2026-2027")
            .equals("boekjaren.0.state", "open")
            .equals("boekjaren.0.first", true)
            .equals("next", json!({ "from": "2027-09-01", "to": "2028-08-31" }))
            .equals("canEdit", can_edit);
    }
    for user in &others[2..] {
        as_user(app.get(BOEKJAREN), user).await.assert_forbidden();
    }
    app.get(BOEKJAREN).await.assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-15): a boekjaar is open, afgesloten or
// vastgesteld; the penningmeester reopens a closed one with a reason until the ALV adopts it.
#[laravel::test]
async fn the_penningmeester_opens_closes_reopens_and_adopts_a_boekjaar(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let first = first_boekjaar(&pen).await?.id;
    let queue = queue::fake();

    as_user(app.post(BOEKJAREN), &pen).await.assert_redirect();
    let page = as_user(app.get(BOEKJAREN), &pen).await;
    page.assert_inertia()
        .has_count("boekjaren", 2)
        .equals("boekjaren.0.label", "2027-2028")
        .equals("boekjaren.0.first", false)
        .equals("next", json!({ "from": "2028-09-01", "to": "2029-08-31" }));

    as_user(app.post(format!("{BOEKJAREN}/{first}/afsluiting")), &pen)
        .await
        .assert_redirect();
    assert_eq!(state_of(&pen, first).await?, (BoekjaarState::Afgesloten, None));
    // NOTE: reliability.md and BW 2:10 lid 1: a closed boekjaar takes no new entry.
    let refused = transfer(&pen, date(2027, 3, 1)).await.expect_err("a closed boekjaar");
    assert_eq!(refused.status(), 422, "{refused}");
    transfer(&pen, date(2027, 9, 1)).await?;

    for reason in ["", "   "] {
        as_user(
            app.post(format!("{BOEKJAREN}/{first}/heropening"))
                .form([("reason", reason)]),
            &pen,
        )
        .await
        .assert_invalid_messages(&[("reason", "reopenReason")]);
    }
    assert_eq!(queue.pushed::<ReopenedNotice>().len(), 0);
    as_user(
        app.post(format!("{BOEKJAREN}/{first}/heropening"))
            .form([("reason", "Late bon")]),
        &pen,
    )
    .await
    .assert_redirect();
    assert_eq!(state_of(&pen, first).await?, (BoekjaarState::Open, None));
    assert_eq!(queue.pushed::<ReopenedNotice>().len(), 1, "the bestuur hears of it");
    transfer(&pen, date(2027, 3, 1)).await?;

    as_user(app.post(format!("{BOEKJAREN}/{first}/afsluiting")), &pen)
        .await
        .assert_redirect();
    // NOTE: BW 2:48 lid 1: the ALV adopts the jaarstukken after the boekjaar.
    for alv in ["2027-08-31", ""] {
        as_user(
            app.post(format!("{BOEKJAREN}/{first}/vaststelling"))
                .form([("alv_on", alv)]),
            &pen,
        )
        .await
        .assert_invalid_messages(&[("alv_on", "alvOn")]);
    }
    as_user(
        app.post(format!("{BOEKJAREN}/{first}/vaststelling"))
            .form([("alv_on", "2027-10-14")]),
        &pen,
    )
    .await
    .assert_redirect();
    assert_eq!(
        state_of(&pen, first).await?,
        (BoekjaarState::Vastgesteld, Some(date(2027, 10, 14)))
    );

    // A vastgesteld boekjaar is final.
    as_user(
        app.post(format!("{BOEKJAREN}/{first}/heropening"))
            .form([("reason", "Nog een bon")]),
        &pen,
    )
    .await
    .assert_not_found();
    as_user(app.post(format!("{BOEKJAREN}/{first}/afsluiting")), &pen)
        .await
        .assert_not_found();
    pen.vereniging_id
        .scope(async || {
            for action in [
                AuditAction::BoekjaarClosed,
                AuditAction::BoekjaarReopened,
                AuditAction::BoekjaarVastgesteld,
            ] {
                assert!(
                    AuditRecord::query()
                        .filter(AuditRecord::action.eq(action))
                        .exists()
                        .await?,
                    "{action:?} is audited"
                );
            }
            Ok(())
        })
        .await
}

// NOTE: BW 2:10a: another length than twelve months needs the date of the statuten change, and a
// boekjaar ends with a month (Uitvoeringsregeling AWR 1994 art. 25, #276).
#[laravel::test]
async fn a_transition_year_needs_its_statuten_date_and_a_month_end(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app, &["2026-09-01"]).await?;

    for (fields, field, message) in [
        (vec![("ends_on", "2028-12-31")], "statuten_on", "statutenOn"),
        (
            vec![("ends_on", "2028-12-15"), ("statuten_on", "2027-06-01")],
            "ends_on",
            "boekjaarEnd",
        ),
        (
            vec![("ends_on", "2027-06-30"), ("statuten_on", "2027-06-01")],
            "ends_on",
            "boekjaarEnd",
        ),
    ] {
        as_user(app.post(BOEKJAREN).form(fields), &pen)
            .await
            .assert_invalid_messages(&[(field, message)]);
    }
    pen.vereniging_id
        .scope(async || {
            assert_eq!(Boekjaar::query().count().await?, 1);
            Ok(())
        })
        .await?;

    as_user(
        app.post(BOEKJAREN)
            .form([("ends_on", "2028-12-31"), ("statuten_on", "2027-06-01")]),
        &pen,
    )
    .await
    .assert_redirect();
    pen.vereniging_id
        .scope(async || {
            assert_eq!(
                boekjaren().await?,
                [
                    (date(2026, 9, 1), date(2027, 8, 31)),
                    (date(2027, 9, 1), date(2028, 12, 31))
                ]
            );
            Ok(())
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.12: only the penningmeester opens, closes, reopens and adopts, and
// only the boekjaren of the own vereniging.
#[laravel::test]
async fn only_the_penningmeester_changes_a_boekjaar_of_the_own_vereniging(app: Application) -> laravel::Result<()> {
    let (_, pen) = vereniging(&app, &["2026-09-01"]).await?;
    let (_, pen_b) = vereniging(&app, &["2027-01-01"]).await?;
    let others = other_roles(&pen).await?;
    let first = first_boekjaar(&pen).await?.id;

    let actions = |id: BoekjaarId| {
        [
            (BOEKJAREN.to_owned(), vec![]),
            (format!("{BOEKJAREN}/{id}/afsluiting"), vec![]),
            (format!("{BOEKJAREN}/{id}/heropening"), vec![("reason", "Late bon")]),
            (format!("{BOEKJAREN}/{id}/vaststelling"), vec![("alv_on", "2027-10-14")]),
        ]
    };
    for user in &others {
        for (url, fields) in actions(first) {
            as_user(app.post(url).form(fields), user).await.assert_forbidden();
        }
    }
    // B's penningmeester reaches none of A's boekjaren, and sees only B's own.
    for (url, fields) in actions(first).into_iter().skip(1) {
        as_user(app.post(url).form(fields), &pen_b).await.assert_not_found();
    }
    as_user(app.get(BOEKJAREN), &pen_b)
        .await
        .assert_inertia()
        .has_count("boekjaren", 1)
        .equals("boekjaren.0.label", "2027");
    pen.vereniging_id
        .scope(async || {
            assert_eq!(boekjaren().await?, [(date(2026, 9, 1), date(2027, 8, 31))]);
            Ok(())
        })
        .await?;
    assert_eq!(state_of(&pen, first).await?, (BoekjaarState::Open, None));

    Ok(())
}
