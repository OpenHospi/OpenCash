// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Leaving OpenCash (docs/ARCHITECTURE.md 4.11; verwerkersovereenkomst art. 15 to 17): the bestuur's
//! own end date, the read-only days after it, and the deletion a person of the OpenCash team runs.

use std::collections::BTreeSet;

use app::config::database::ADMIN_CONNECTION;
use app::encryption;
use app::mail::{DeletionConfirmedMail, LeavingMail, LeavingNotice, LeavingWithdrawnMail, LeavingWithdrawnNotice};
use app::models::Locale;
use app::models::{
    AuditAction, AuditRecord, CongressusSync, Grant, Kostenplaats, LeaveError, Person, TENANT_TABLES, User, UserId,
    Vereniging, VerenigingId, today,
};
use laravel::db::{self, col};
use laravel::http::client;
use laravel::mail;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use super::congressus_sync::{at_night_slot, congressus, page, with_key};
use super::database::{unique_id, with_own_database};
use super::documents::session;
use super::verenigingen::{accepted, give_role, member, vereniging};

const LEAVE: &str = "/settings/vertrek";

async fn leave(
    app: &Application,
    vereniging: VerenigingId,
    user: &User,
    leaves_on: Date,
    bewaarplicht: bool,
) -> TestResponse {
    let mut fields = vec![("leaves_on", leaves_on.to_string())];
    if bewaarplicht {
        fields.push(("bewaarplicht", "1".to_owned()));
    }
    app.put(LEAVE)
        .acting_as(user)
        .with_session(session(vereniging))
        .from("/settings/export")
        .form(fields)
        .await
}

async fn withdraw(app: &Application, vereniging: VerenigingId, user: &User) -> TestResponse {
    app.delete(LEAVE)
        .acting_as(user)
        .with_session(session(vereniging))
        .from("/settings/export")
        .await
}

/// Registers a bestuurslid in the current vereniging, which `pen` appoints.
async fn bestuurslid(pen: &User, name: &str) -> laravel::Result<User> {
    let user = member(name).await?;
    give_role(pen, user.id, Grant::Bestuur).await?;

    Ok(user)
}

/// Sets the end date as a bestuurslid does, with the bewaarplicht ticked.
async fn set_end_date(app: &Application, vereniging: VerenigingId, bestuurslid: &User, leaves_on: Date) {
    leave(app, vereniging, bestuurslid, leaves_on, true)
        .await
        .assert_redirect();
}

async fn actors(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<Vec<Option<UserId>>> {
    vereniging
        .scope(async || {
            Ok(AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .order_by(AuditRecord::id)
                .get()
                .await?
                .into_iter()
                .map(|record| record.actor_id)
                .collect())
        })
        .await
}

fn later(days: i64) -> Date {
    today()
        .expect("a date in the Netherlands")
        .checked_add(days.days())
        .expect("a date")
}

async fn leaves_on(vereniging: VerenigingId) -> laravel::Result<Option<Date>> {
    vereniging
        .scope(async || Ok(Vereniging::find_or_fail(vereniging).await?.leaves_on))
        .await
}

// NOTE: verwerkersovereenkomst art. 15 lid 2 and 3; decision 10 on #759 (2026-12-18): one bestuurslid
// sets the end date, today or later, with the bewaarplicht ticked; the bestuur and the role address
// get a mail.
#[laravel::test]
async fn one_bestuurslid_sets_the_end_date_and_the_bestuur_and_role_address_hear_of_it(
    app: Application,
) -> laravel::Result<()> {
    let queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    let bestuur = a
        .scope(async || {
            let bestuur = bestuurslid(&pen, "Bestuurslid").await?;
            member("Lid").await?;
            let sealed =
                encryption::encrypt(a, &format!("verenigingen/{a}/role_address"), b"bestuur@example.test").await?;
            db::query!("UPDATE verenigingen SET role_address = {sealed} WHERE id = {a}")
                .update()
                .await?;
            Ok(bestuur)
        })
        .await?;

    leave(&app, a, &bestuur, later(10), false)
        .await
        .assert_redirect_back_with_errors(&["bewaarplicht"]);
    leave(&app, a, &bestuur, later(-1), true)
        .await
        .assert_redirect_back_with_errors(&["leaves_on"]);
    assert_eq!(leaves_on(a).await?, None);
    assert!(queue.pushed::<LeavingNotice>().is_empty());

    leave(&app, a, &bestuur, later(10), true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, Some(later(10)), "one bestuurslid sets it");
    let page = app
        .get("/settings/export")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    assert_eq!(
        page.assert_inertia().prop("leaving"),
        Some(&json!({ "leavesOn": later(10), "readOnlyUntil": null }))
    );
    let pushed = queue.pushed::<LeavingNotice>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    assert_eq!((job.vereniging, job.leaves_on), (a, later(10)));
    let mail = mail::fake();
    app.job(LeavingNotice { ..*job }).await.assert_succeeded();
    mail.assert_sent_times::<LeavingMail>(3);
    for to in ["pen@example.test", "Bestuurslid@example.test", "bestuur@example.test"] {
        mail.assert_sent_to::<LeavingMail>(to);
    }
    assert!(
        !mail
            .sent::<LeavingMail>()
            .iter()
            .any(|sent| sent.has_to("Lid@example.test")),
        "a member without a role hears nothing"
    );

    // Any bestuurslid moves the date until it passes.
    leave(&app, a, &pen, later(0), true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, Some(later(0)));
    assert_eq!(
        actors(a, AuditAction::LeaveDateSet).await?,
        vec![Some(bestuur.id), Some(pen.id)]
    );

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_and_the_bestuur_set_and_withdraw(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let others = a
        .scope(async || {
            let kascommissie = member("Kascommissielid").await?;
            give_role(
                &pen,
                kascommissie.id,
                Grant::Kascommissie {
                    appointed_on: later(-30),
                },
            )
            .await?;
            let aspirant = member("Aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            Ok([kascommissie, aspirant, member("Lid").await?])
        })
        .await?;

    let bestuur = a.scope(async || bestuurslid(&pen, "Bestuurslid").await).await?;
    for user in &others {
        leave(&app, a, user, later(10), true).await.assert_forbidden();
    }
    assert_eq!(leaves_on(a).await?, None);
    leave(&app, a, &bestuur, later(10), true).await.assert_redirect();
    for user in &others {
        withdraw(&app, a, user).await.assert_forbidden();
    }
    assert_eq!(leaves_on(a).await?, Some(later(10)));
    // A penningmeester of B signed in to B sets and withdraws B's date only.
    leave(&app, b, &pen_b, later(5), true).await.assert_redirect();
    assert_eq!(
        (leaves_on(a).await?, leaves_on(b).await?),
        (Some(later(10)), Some(later(5)))
    );
    withdraw(&app, b, &pen_b).await.assert_redirect();
    assert_eq!(
        (leaves_on(a).await?, leaves_on(b).await?),
        (Some(later(10)), None),
        "B withdraws nothing of A"
    );

    Ok(())
}

// NOTE: verwerkersovereenkomst art. 15 lid 4: after the end date everything stays readable and the
// export downloads for 30 days, but nothing changes; art. 15 lid 2: a passed date no longer moves.
#[laravel::test]
async fn after_the_end_date_the_vereniging_reads_only(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    set_end_date(&app, a, &pen, later(0)).await;
    let add = async |number: i32| {
        app.post("/kostenplaatsen")
            .acting_as(&pen)
            .with_session(session(a))
            .from("/settings/kostenplaatsen")
            .json(json!({ "number": number, "name": "Lustrum", "is_commissie": false }))
            .await
    };
    add(500).await.assert_redirect();

    app.travel(1.day());
    add(501).await.assert_forbidden();
    leave(&app, a, &pen, later(10), true).await.assert_forbidden();
    app.get("/settings/kostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok();
    let kept = a
        .scope(async || Kostenplaats::query().filter(Kostenplaats::number.ge(500)).count().await)
        .await?;
    assert_eq!(kept, 1);
    let moved = a.scope(async || Vereniging::set_leaving(&pen, later(10)).await).await;
    assert!(matches!(
        moved.as_ref().err().and_then(|error| error.downcast_ref()),
        Some(LeaveError::Passed)
    ));
    app.delete("/sign-in")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_redirect();

    Ok(())
}

// NOTE: decision 10 on #759 (2026-12-18) and owner decision on #1390 (2026-12-21): any bestuurslid
// withdraws the notice until the last of the 30 read-only days, and everything works again at once.
#[laravel::test]
async fn the_bestuur_withdraws_the_notice_until_the_last_read_only_day(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let bestuur = a.scope(async || bestuurslid(&pen, "Bestuurslid").await).await?;
    withdraw(&app, a, &bestuur).await.assert_not_found();
    let add = async |number: i32| {
        app.post("/kostenplaatsen")
            .acting_as(&pen)
            .with_session(session(a))
            .from("/settings/kostenplaatsen")
            .json(json!({ "number": number, "name": "Lustrum", "is_commissie": false }))
            .await
    };
    let can_withdraw = async || {
        app.get("/settings/export")
            .acting_as(&bestuur)
            .with_session(session(a))
            .await
            .assert_inertia()
            .prop("canWithdraw")
            .cloned()
    };

    leave(&app, a, &pen, later(3), true).await.assert_redirect();
    assert_eq!(can_withdraw().await, Some(json!(true)));
    withdraw(&app, a, &bestuur).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, None, "another bestuurslid withdraws it");

    set_end_date(&app, a, &pen, later(0)).await;
    app.travel(1.day());
    add(500).await.assert_forbidden();
    assert_eq!(can_withdraw().await, Some(json!(true)), "the first read-only day");
    withdraw(&app, a, &bestuur).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, None);
    assert_eq!(
        a.scope(async || a.read_only().await).await?,
        None,
        "active again at once"
    );
    add(500).await.assert_redirect();

    set_end_date(&app, a, &pen, later(0)).await;
    app.travel(30.days());
    assert_eq!(can_withdraw().await, Some(json!(true)), "the last read-only day");
    withdraw(&app, a, &bestuur).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, None);
    assert_eq!(
        actors(a, AuditAction::LeaveDateWithdrawn).await?,
        vec![Some(bestuur.id); 3]
    );

    set_end_date(&app, a, &pen, later(0)).await;
    app.travel(31.days());
    assert_eq!(
        can_withdraw().await,
        Some(json!(false)),
        "the day the deletion may start"
    );
    withdraw(&app, a, &bestuur).await.assert_status(422);
    assert_eq!(leaves_on(a).await?, Some(later(-31)));
    let withdrawn = a.scope(async || Vereniging::withdraw_leaving(&bestuur).await).await;
    assert!(matches!(
        withdrawn.as_ref().err().and_then(|error| error.downcast_ref()),
        Some(LeaveError::Passed)
    ));
    leave(&app, a, &pen, later(10), true).await.assert_forbidden();

    Ok(())
}

// NOTE: #1390: during the read-only days only a bestuurslid withdraws, and only its own vereniging's
// notice.
#[laravel::test]
async fn only_the_bestuur_withdraws_during_the_read_only_days(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let others = a
        .scope(async || {
            let kascommissie = member("Kascommissielid").await?;
            give_role(
                &pen,
                kascommissie.id,
                Grant::Kascommissie {
                    appointed_on: later(-30),
                },
            )
            .await?;
            let aspirant = member("Aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            Ok([kascommissie, aspirant, member("Lid").await?])
        })
        .await?;
    set_end_date(&app, a, &pen, later(0)).await;
    set_end_date(&app, b, &pen_b, later(0)).await;
    app.travel(1.day());

    for user in &others {
        withdraw(&app, a, user).await.assert_forbidden();
    }
    assert_eq!(leaves_on(a).await?, Some(later(-1)));
    withdraw(&app, b, &pen_b).await.assert_redirect();
    assert_eq!(
        (leaves_on(a).await?, leaves_on(b).await?),
        (Some(later(-1)), None),
        "B withdraws nothing of A"
    );
    withdraw(&app, a, &pen).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, None);

    Ok(())
}

// NOTE: owner decision on #1416 (2026-12-21): a withdrawal, before the end date or during the
// read-only days, mails the bestuur and the role address who withdrew and that the vereniging stays.
#[laravel::test]
async fn a_withdrawal_tells_the_bestuur_and_the_role_address(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    b.scope(async || bestuurslid(&pen_b, "BestuurB").await).await?;
    let (bestuur, lid) = a
        .scope(async || {
            let bestuur = bestuurslid(&pen, "Bestuurslid").await?;
            let lid = member("Lid").await?;
            let sealed =
                encryption::encrypt(a, &format!("verenigingen/{a}/role_address"), b"bestuur@example.test").await?;
            db::query!("UPDATE verenigingen SET role_address = {sealed} WHERE id = {a}")
                .update()
                .await?;
            Ok((bestuur, lid))
        })
        .await?;
    set_end_date(&app, b, &pen_b, later(10)).await;

    // Three mails: B's penningmeester shares the address of A's.
    let check = async |withdrawals: usize, when: &str| -> laravel::Result<()> {
        let pushed = queue.pushed::<LeavingWithdrawnNotice>();
        assert_eq!(pushed.len(), withdrawals, "{when}");
        let job = pushed[withdrawals - 1].job();
        assert_eq!((job.vereniging, job.by), (a, bestuur.id), "{when}");
        let mail = mail::fake();
        app.job(LeavingWithdrawnNotice { ..*job }).await.assert_succeeded();
        mail.assert_sent_times::<LeavingWithdrawnMail>(3);
        for to in ["pen@example.test", "Bestuurslid@example.test", "bestuur@example.test"] {
            mail.assert_sent_to::<LeavingWithdrawnMail>(to);
        }
        for sent in mail.sent::<LeavingWithdrawnMail>() {
            assert!(
                !sent.has_to("Lid@example.test") && !sent.has_to("BestuurB@example.test"),
                "neither a member nor another vereniging hears of it ({when})"
            );
            assert!(sent.html().unwrap_or_default().contains("Bestuurslid"), "{when}");
        }
        Ok(())
    };

    set_end_date(&app, a, &pen, later(10)).await;
    withdraw(&app, a, &lid).await.assert_forbidden();
    assert!(
        queue.pushed::<LeavingWithdrawnNotice>().is_empty(),
        "a refused withdrawal mails nothing"
    );
    withdraw(&app, a, &bestuur).await.assert_redirect();
    check(1, "before the end date").await?;

    set_end_date(&app, a, &pen, later(0)).await;
    app.travel(1.day());
    withdraw(&app, a, &bestuur).await.assert_redirect();
    check(2, "during the read-only days").await?;
    assert_eq!(leaves_on(b).await?, Some(later(9)), "B's notice stands");

    Ok(())
}

// NOTE: #1390: a rejection, a suspension and the end of a vereffening are no notice of the vereniging,
// so nothing withdraws them.
#[laravel::test]
async fn a_rejected_suspended_or_liquidated_vereniging_withdraws_nothing(app: Application) -> laravel::Result<()> {
    for state in ["rejected", "suspended", "liquidated"] {
        let (a, pen) = vereniging(&app, state).await?;
        let yesterday = later(-1);
        a.scope(async || {
            match state {
                "rejected" => db::query!("UPDATE verenigingen SET status = 'rejected', leaves_on = {yesterday} WHERE id = {a}"),
                "suspended" => db::query!(
                    "UPDATE verenigingen SET status = 'suspended', suspended_from = status, leaves_on = {yesterday} WHERE id = {a}"
                ),
                _ => db::query!(
                    "UPDATE verenigingen SET leaves_on = {yesterday}, liquidation_ended_on = {yesterday},
                     liquidation_recorded_on = {yesterday} WHERE id = {a}"
                ),
            }
            .statement()
            .await
            .map(drop)
        })
        .await?;

        let page = app
            .get("/settings/export")
            .acting_as(&pen)
            .with_session(session(a))
            .await;
        assert_eq!(
            page.assert_inertia().prop("canWithdraw"),
            Some(&json!(false)),
            "{state}"
        );
        withdraw(&app, a, &pen).await.assert_forbidden();
        assert_eq!(leaves_on(a).await?, Some(yesterday), "{state}");
    }

    Ok(())
}

// NOTE: #1390: the lock and the date keep a withdrawal and the exit deletion apart: one withdrawn on
// the last read-only day is not due the day after, and once the deletion took the key the notice
// stands, whatever the date.
#[laravel::test]
async fn a_withdrawal_and_the_exit_deletion_never_both_succeed(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let start = async || {
        let today = today()?;
        a.scope(async || {
            db::query!("SELECT start_exit_deletion({today})")
                .scalar::<String>()
                .await
                .map(Option::unwrap_or_default)
        })
        .await
    };
    set_end_date(&app, a, &pen, later(0)).await;
    app.travel(30.days());
    withdraw(&app, a, &pen).await.assert_redirect();
    app.travel(1.day());
    assert_eq!(start().await?, "not_due", "a withdrawn notice is never deleted");

    set_end_date(&app, a, &pen, later(0)).await;
    app.travel(31.days());
    assert_eq!(start().await?, "deleting");
    app.travel((-1).days());
    withdraw(&app, a, &pen).await.assert_status(422);
    let withdrawn = a.scope(async || Vereniging::withdraw_leaving(&pen).await).await;
    assert!(matches!(
        withdrawn.as_ref().err().and_then(|error| error.downcast_ref()),
        Some(LeaveError::Passed)
    ));
    assert_eq!(
        leaves_on(a).await?,
        Some(later(-30)),
        "the key went, so the notice stands"
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 (#809, #1390): no job reads for a vereniging in its read-only
// days, and once its notice is withdrawn the night run reads Congressus again.
#[laravel::test]
async fn the_night_run_reads_congressus_again_after_a_withdrawal(app: Application) -> laravel::Result<()> {
    let _http = congressus(page(Vec::new(), None));
    let (a, pen) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen).await;
    set_end_date(&app, a, &pen, later(0)).await;
    let queue = queue::fake();
    at_night_slot(&app, a)?;
    CongressusSync::dispatch_due().await?;
    queue.assert_pushed_times::<CongressusSync>(0);

    withdraw(&app, a, &pen).await.assert_redirect();
    CongressusSync::dispatch_due().await?;

    queue.assert_pushed_times::<CongressusSync>(1);

    Ok(())
}

// NOTE: BW 2:19 lid 5 and verwerkersovereenkomst art. 17 lid 3: a dissolved vereniging works on until
// the vereffening ends, then reads only; the 90 days start then, never at dissolution.
#[laravel::test]
async fn the_90_days_of_a_dissolved_vereniging_start_when_the_vereffening_ends(
    app: Application,
) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    app.command_args(["vereniging:liquidated", &a.to_string(), &later(0).to_string()])
        .await
        .assert_successful();

    let found = a.scope(async || Vereniging::find_or_fail(a).await).await?;
    assert_eq!(found.read_only_from(), Some(later(1)));
    assert_eq!(found.deletable_from(), Some(later(91)));
    assert_eq!(
        Vereniging {
            leaves_on: Some(later(0)),
            liquidation_ended_on: None,
            ..found
        }
        .deletable_from(),
        Some(later(31))
    );

    Ok(())
}

// NOTE: verwerkersovereenkomst art. 17 lid 3 and #809: a vereffening recorded long after it ended,
// or with a mistyped date, still gets its 90 days of export from the day it is recorded.
#[laravel::test]
async fn a_vereffening_recorded_late_still_gets_its_90_days(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let long_ago = today()?.checked_sub(200.days())?;
    app.command_args(["vereniging:liquidated", &a.to_string(), &long_ago.to_string()])
        .await
        .assert_successful();

    let found = a.scope(async || Vereniging::find_or_fail(a).await).await?;
    assert_eq!(found.liquidation_recorded_on, Some(today()?));
    assert_eq!(found.deletable_from(), Some(later(91)));
    for day in [later(1), later(90)] {
        let due = db::query!("SELECT verenigingen_to_delete({day})")
            .select_as::<VerenigingId>()
            .await?;
        assert!(!due.contains(&a), "not due on {day}");
    }

    Ok(())
}

#[derive(db::FromRow)]
struct Table {
    name: String,
}

/// The tables that hold a `vereniging_id`, as the database has them.
async fn tables_with_a_vereniging() -> laravel::Result<BTreeSet<String>> {
    Ok(db::query!(
        "SELECT c.table_name::text AS name FROM information_schema.columns c
           JOIN information_schema.tables t ON t.table_schema = c.table_schema AND t.table_name = c.table_name
          WHERE c.table_schema = 'public' AND c.column_name = 'vereniging_id' AND t.table_type = 'BASE TABLE'"
    )
    .select_as::<Table>()
    .await?
    .into_iter()
    .map(|table| table.name)
    .collect())
}

#[laravel::test]
async fn the_deletion_knows_every_table_of_a_vereniging(_app: Application) -> laravel::Result<()> {
    let known: BTreeSet<String> = TENANT_TABLES.iter().map(|&table| table.to_owned()).collect();
    assert_eq!(known.len(), TENANT_TABLES.len(), "each table once");
    assert_eq!(tables_with_a_vereniging().await?, known);

    // A table that refers to a vereniging's rows without a `vereniging_id` of its own would escape
    // the deletion, so none exists.
    #[derive(db::FromRow)]
    struct Reference {
        child: String,
        parent: String,
    }
    let references = db::query!(
        "SELECT conrelid::regclass::text AS child, confrelid::regclass::text AS parent
           FROM pg_constraint WHERE contype = 'f' AND connamespace = 'public'::regnamespace"
    )
    .select_as::<Reference>()
    .await?;
    let escaping: BTreeSet<&str> = references
        .iter()
        .filter(|reference| reference.parent == "verenigingen" || known.contains(&reference.parent))
        .map(|reference| reference.child.as_str())
        .filter(|child| *child != "verenigingen" && !known.contains(*child))
        .collect();
    assert!(escaping.is_empty(), "{escaping:?} refer to a vereniging's rows");

    Ok(())
}

#[laravel::test]
async fn deleting_a_key_that_is_gone_already_is_no_error(_app: Application) -> laravel::Result<()> {
    let gone: VerenigingId = 987_654_321_012.into();

    encryption::delete_key(gone).await
}

/// Records a hold on `vereniging`, or lifts it, as the stichting's bestuur on the admin connection.
async fn hold(vereniging: VerenigingId, action: &str) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
             VALUES ('synthetic-sub', 'bestuur', {action}, {vereniging})"
        )
        .statement()
        .await
    })
    .await
    .map(drop)
}

// NOTE: decision 4 on #759, docs/ARCHITECTURE.md 4.11 and 4.14, verwerkersovereenkomst art. 16: the
// schedule deletes a vereniging after the 30 days, never while an order to preserve data runs; the
// key goes first, then every row and document, and nothing of another vereniging changes.
#[laravel::test]
async fn the_schedule_deletes_a_vereniging_that_left_key_first_and_keeps_nothing(
    app: Application,
) -> laravel::Result<()> {
    with_own_database(
        &app,
        "the_schedule_deletes_a_vereniging_that_left",
        4,
        &[],
        async |own| {
            storage::fake("local")?;
            let start = unique_id();
            db::query!("SELECT setval('verenigingen_id_seq', {start})")
                .statement()
                .await?;
            own.command_args(["vereniging:create", "Weg", "Pen", "pen@example.test", "2026-09-01"])
                .await
                .assert_successful();
            let gone: VerenigingId = db::query!("SELECT last_value FROM verenigingen_id_seq")
                .scalar::<VerenigingId>()
                .await?
                .expect("a vereniging");
            let kept: VerenigingId = 2.into();
            let mail = mail::fake();
            let pen = gone.scope(async || User::query().first_or_fail().await).await?;
            let bestuur = gone
                .scope(async || {
                    accepted(pen.id).await?;
                    bestuurslid(&pen, "bestuur").await
                })
                .await?;
            // It left 40 days ago; on its 30th read-only day the schedule keeps it.
            own.travel((-40).days());
            gone.scope(async || Vereniging::set_leaving(&bestuur, later(0)).await)
                .await?;
            own.travel(30.days());
            Vereniging::delete_departed().await?;
            assert!(gone.scope(async || Vereniging::find(gone).await).await?.is_some());
            own.travel_back();
            // Joining the bestuur after the end date was set brings no confirmation.
            gone.scope(async || bestuurslid(&pen, "later").await.map(drop)).await?;
            for (session, user) in [("gone-session", pen.id), ("kept-session", UserId::from(1))] {
                db::query!(
                    "INSERT INTO sessions (id, user_id, payload, last_activity) VALUES ({session}, {user}, '', now())"
                )
                .statement()
                .await?;
            }
            // A suspension of each vereniging, with its reason beside its record.
            db::using_connection(ADMIN_CONNECTION, async {
                for vereniging in [gone, 2.into()] {
                    db::transaction(async |_| {
                        db::query!(
                            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                         VALUES ('synthetic-sub', 'bestuur', 'vereniging_suspended', {vereniging})"
                        )
                        .statement()
                        .await?;
                        db::query!(
                            "INSERT INTO admin_audit_reasons (record_id, reason)
                         VALUES (currval('admin_audit_records_id_seq'), 'Synthetische reden')"
                        )
                        .statement()
                        .await
                    })
                    .await?;
                }
                Ok::<(), laravel::Error>(())
            })
            .await?;
            storage::put(&format!("documents/{gone}/1/original"), b"sealed".to_vec()).await?;
            storage::put(&format!("bank_files/{gone}/1/original"), b"sealed".to_vec()).await?;
            hold(gone, "hold_started").await?;
            Vereniging::delete_departed().await?;
            assert!(
                gone.scope(async || Vereniging::find(gone).await).await?.is_some(),
                "a hold keeps it"
            );
            hold(gone, "hold_lifted").await?;

            Vereniging::delete_departed().await?;

            let bao = own.config().section::<app::config::services::OpenBao>().clone();
            let key = client::get(format!("{}/v1/transit/keys/vereniging-{gone}", bao.address))
                .token(&bao.token)
                .await?;
            assert_eq!(key.status().as_u16(), 404, "the key is gone, so nothing of it decrypts");
            for &table in TENANT_TABLES {
                let left = gone
                    .scope(async || db::table(table).filter(col("vereniging_id").eq(gone)).count().await)
                    .await?;
                assert_eq!(left, 0, "{table} keeps nothing of the vereniging");
            }
            assert!(gone.scope(async || Vereniging::find(gone).await).await?.is_none());
            assert!(!storage::exists(&format!("documents/{gone}/1/original")).await?);
            assert!(!storage::exists(&format!("bank_files/{gone}/1/original")).await?);
            assert!(kept.scope(async || Vereniging::find(kept).await).await?.is_some());
            let sessions = db::query!("SELECT id FROM sessions WHERE id IN ('gone-session', 'kept-session')")
                .select_as::<String>()
                .await?;
            assert_eq!(sessions, ["kept-session"], "the sessions of its users go too");
            let reasons = db::using_connection(ADMIN_CONNECTION, async {
                db::query!(
                    "SELECT r.vereniging_id FROM admin_audit_reasons a JOIN admin_audit_records r ON r.id = a.record_id"
                )
                .select_as::<VerenigingId>()
                .await
            })
            .await?;
            assert_eq!(reasons, [kept], "the reasons of its suspensions go too");
            let suspensions = db::using_connection(ADMIN_CONNECTION, async {
                db::query!("SELECT count(*) FROM admin_audit_records WHERE action = 'vereniging_suspended'")
                    .scalar::<i64>()
                    .await
            })
            .await?;
            assert_eq!(suspensions, Some(2), "the admin log keeps the records of both");
            // NOTE: decision on #104 (2026-12-18) and decision 4 on #759: the bestuur of the day the end
            // date was set and the address of the signup hear it once the key is gone.
            mail.assert_queued_times::<DeletionConfirmedMail>(2);
            for address in ["pen@example.test", "bestuur@example.test"] {
                mail.assert_queued_to::<DeletionConfirmedMail>(address);
            }

            Ok(())
        },
    )
    .await
}

// NOTE: decision on #494 (2026-12-18), docs/ARCHITECTURE.md 4.11: the confirmation keeps its
// addresses encrypted with the application key until it is sent, and no longer.
#[laravel::test]
async fn the_confirmation_keeps_its_addresses_only_until_it_is_sent(app: Application) -> laravel::Result<()> {
    let envs = [("QUEUE_CONNECTION", "database"), ("MAIL_MAILER", "log")];
    with_own_database(&app, "the_confirmation_keeps_its_addresses", 2, &envs, async |own| {
        let person = Person {
            name: "Synthetische Pen".to_owned(),
            email: "weg@example.test".to_owned(),
        };
        mail::to(&person)
            .queue(DeletionConfirmedMail::new(Locale::Nl, "Weg")?)
            .await?;
        let payloads = db::query!("SELECT payload FROM jobs").select_as::<String>().await?;
        assert_eq!(payloads.len(), 1, "the mail waits in the queue");
        assert!(
            !payloads[0].contains("weg@example.test") && !payloads[0].contains("Synthetische"),
            "the queue holds the address encrypted"
        );
        own.command("queue:work --stop-when-empty").await.assert_successful();

        for table in ["jobs", "failed_jobs"] {
            let left = db::table(table).count().await?;
            assert_eq!(left, 0, "{table} keeps no address once the mail is sent");
        }

        Ok(())
    })
    .await
}

// NOTE: #809: the app's token cannot delete a key, so a founding that fails leaves its key, which
// wraps no data key, and says so.
#[laravel::test]
async fn a_failed_founding_leaves_no_vereniging_and_says_its_key_stays(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_failed_founding_deletes_its_key", 1, &[], async |own| {
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        let failed = start + 1;
        let bao = own.config().section::<app::config::services::OpenBao>().clone();

        // A first boekjaar that ends in the middle of a month is refused after the key was made.
        let run = own
            .command_args([
                "vereniging:create",
                "Mis",
                "Pen",
                "pen@example.test",
                "2026-11-14",
                "--first-ends-on",
                "2027-08-15",
            ])
            .await;
        run.assert_failed()
            .assert_error_output_contains("stays in OpenBao and wraps nothing");

        let key = client::get(format!("{}/v1/transit/keys/vereniging-{failed}", bao.address))
            .token(&bao.token)
            .await?;
        assert_eq!(key.status().as_u16(), 200, "the key stays");
        let id = VerenigingId::from(failed);
        assert!(id.scope(async || Vereniging::find(id).await).await?.is_none());

        Ok(())
    })
    .await
}

// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4 (docs/ARCHITECTURE.md 4.11): no path in the app deletes
// posted bookkeeping or its documents; only the deletion of a vereniging that left removes them.
#[laravel::test]
async fn no_route_deletes_posted_bookkeeping_or_its_documents(app: Application) {
    let listed = app.command("route:list --json").await;
    let routes: Value = serde_json::from_str(listed.output()).expect("route:list prints JSON");
    let deleting: BTreeSet<String> = routes
        .as_array()
        .expect("a list of routes")
        .iter()
        .filter(|route| route.to_string().contains("DELETE"))
        .map(|route| route["uri"].as_str().unwrap_or_default().to_owned())
        .collect();
    let allowed: BTreeSet<String> = [
        // The skipped items of "Aan de slag", which hold no bookkeeping.
        "/aan-de-slag/overgeslagen",
        "/account/passkeys/{passkey}",
        "/admin/sign-in",
        // Lifts a preservation order, a line in the admin audit log.
        "/admin/verenigingen/{admin_vereniging}/hold",
        "/admin/verenigingen/{admin_vereniging}/suspension",
        // Refuses a takeover request, a line in the admin audit log; the request stays.
        "/admin/verenigingen/{admin_vereniging}/takeover",
        // A payment recorded in error in the register of payments to people, which books nothing.
        "/betalingen-aan-personen/{betaling}",
        // A read-in XAF before its confirmation, which books nothing; the database keeps a confirmed one.
        "/beginbalans/xaf",
        "/boekingen/concepten/{concept}",
        // Stopping a recurring booking, which keeps every entry it was booked as.
        "/boekingen/terugkerend/{recurring}",
        // The Congressus API key, which is no bookkeeping.
        "/integrations/congressus",
        // The MCP-koppeling switched off, which ends access and keeps no bookkeeping.
        "/integrations/mcp",
        // The Mollie connection, whose tokens are no bookkeeping.
        "/integrations/mollie",
        // The Ponto link, whose token and account list are no bookkeeping.
        "/integrations/ponto",
        // The Recommand link, whose token is no bookkeeping; the documents it read stay.
        "/integrations/recommand",
        "/kostenplaatsen/{kostenplaats}",
        // Ends a connected MCP client, whose grant and tokens are no bookkeeping.
        "/mcp-grants/{grant}",
        // Erases the personal data of a relatie; the relatie and its lines stay.
        "/relaties/{relatie}",
        "/sessions",
        "/sessions/others",
        "/rapporten/btw/aangiften/{aangifte}",
        "/settings/sign-in/domains/{domain}",
        "/settings/sign-in/issuer",
        // Drops a looked-up KvK number from the session; no row goes.
        "/settings/vereniging/kvk-nummer",
        "/settings/users/{user}/passkey-reset",
        "/settings/users/{user}/role",
        "/settings/vertrek",
        "/sign-in",
        "/subkostenplaatsen/{subkostenplaats}",
        // Only an asset nothing was booked for; its booking line stays.
        "/vaste-activa/{asset}",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(deleting, allowed, "{routes}");
}

/// Returns the banner the app shell shows `user` of `vereniging` on the home page.
async fn banner(app: &Application, vereniging: VerenigingId, user: &User) -> Value {
    app.get("/home")
        .acting_as(user)
        .with_session(session(vereniging))
        .await
        .assert_ok()
        .assert_inertia()
        .prop("shell.banner")
        .cloned()
        .unwrap_or(Value::Null)
}

// NOTE: verwerkersovereenkomst art. 15 lid 2 and 4: everything works until the end date, then the
// export downloads for 30 days while nothing changes; every page says which.
#[laravel::test]
async fn every_page_says_when_the_vereniging_leaves_and_until_when_it_reads_only(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let bestuur = a.scope(async || bestuurslid(&pen, "Bestuurslid").await).await?;
    assert_eq!(banner(&app, a, &pen).await, Value::Null);

    let end = later(2);
    set_end_date(&app, a, &pen, end).await;
    let leaving = json!({ "kind": "leaving", "date": end.to_string() });
    assert_eq!(banner(&app, a, &pen).await, leaving);
    assert_eq!(banner(&app, a, &bestuur).await, leaving);
    assert_eq!(banner(&app, b, &pen_b).await, Value::Null, "another vereniging stays");

    app.travel(2.days());
    assert_eq!(banner(&app, a, &pen).await, leaving, "the end date itself still works");
    app.travel(1.day());
    let until = end.checked_add(30.days())?.to_string();
    assert_eq!(
        banner(&app, a, &pen).await,
        json!({ "kind": "readonly", "date": until })
    );
    app.travel(29.days());
    assert_eq!(
        banner(&app, a, &pen).await,
        json!({ "kind": "readonly", "date": until })
    );
    assert_eq!(banner(&app, b, &pen_b).await, Value::Null);

    Ok(())
}
