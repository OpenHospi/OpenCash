// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Leaving OpenCash (docs/ARCHITECTURE.md 4.11; verwerkersovereenkomst art. 15 to 17): the bestuur's
//! own end date, the read-only days after it, and the deletion a person of the OpenCash team runs.

use std::collections::BTreeSet;

use app::config::database::ADMIN_CONNECTION;
use app::encryption;
use app::http::handlers::language::Locale;
use app::models::{
    AuditAction, AuditRecord, DeletionConfirmedMail, Grant, Kostenplaats, LeaveError, LeaveProposal, Person,
    TENANT_TABLES, User, UserId, Vereniging, VerenigingId, today,
};
use laravel::db::{self, col};
use laravel::http::client;
use laravel::mail;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use super::admin::database_user::broken_links;
use super::database::{unique_id, with_own_database};
use super::documents::session;
use super::verenigingen::{accepted, give_role, member, vereniging};

const LEAVE: &str = "/settings/vertrek";
const CONFIRM: &str = "/settings/vertrek/bevestiging";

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

async fn confirm(app: &Application, vereniging: VerenigingId, user: &User, bewaarplicht: bool) -> TestResponse {
    let fields = if bewaarplicht {
        vec![("bewaarplicht", "1")]
    } else {
        Vec::new()
    };
    app.post(CONFIRM)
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

/// Sets the end date as the bestuur does: `proposer` proposes it and `confirmer` confirms.
async fn set_end_date(app: &Application, vereniging: VerenigingId, proposer: &User, confirmer: &User, leaves_on: Date) {
    leave(app, vereniging, proposer, leaves_on, true)
        .await
        .assert_redirect();
    confirm(app, vereniging, confirmer, true).await.assert_redirect();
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

// NOTE: verwerkersovereenkomst art. 15 lid 2 and 3; decision on #104 (2026-12-18): one bestuurslid
// proposes the end date, today or later, a second confirms, and both confirm the bewaarplicht.
#[laravel::test]
async fn two_bestuursleden_set_the_end_date_and_confirm_the_bewaarplicht(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bestuur, later_bestuur) = a
        .scope(async || {
            let bestuur = bestuurslid(&pen, "Bestuurslid").await?;
            let other = member("Nieuw").await?;
            Ok((bestuur, other))
        })
        .await?;

    leave(&app, a, &bestuur, later(10), false)
        .await
        .assert_redirect_back_with_errors(&["bewaarplicht"]);
    leave(&app, a, &bestuur, later(-1), true)
        .await
        .assert_redirect_back_with_errors(&["leaves_on"]);
    leave(&app, a, &bestuur, later(10), true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, None, "a proposal alone sets nothing");
    confirm(&app, a, &bestuur, true).await.assert_not_found();
    assert_eq!(leaves_on(a).await?, None, "nobody confirms their own proposal");
    confirm(&app, a, &pen, false)
        .await
        .assert_redirect_back_with_errors(&["bewaarplicht"]);
    let page = app
        .get("/settings/export")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    assert_eq!(
        page.assert_inertia().prop("leaving"),
        Some(&json!({
            "leavesOn": null,
            "readOnlyUntil": null,
            "proposal": { "leavesOn": later(10), "by": "Bestuurslid", "byMe": false },
        }))
    );
    confirm(&app, a, &pen, true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, Some(later(10)));
    confirm(&app, a, &pen, true).await.assert_not_found();

    // Moving the date takes two again; the date set before holds until then.
    a.scope(async || give_role(&pen, later_bestuur.id, Grant::Bestuur).await.map(drop))
        .await?;
    leave(&app, a, &pen, later(0), true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, Some(later(10)));
    confirm(&app, a, &later_bestuur, true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, Some(later(0)), "the date moves until it passes");

    assert_eq!(
        actors(a, AuditAction::LeaveDateProposed).await?,
        vec![Some(bestuur.id), Some(pen.id)]
    );
    assert_eq!(
        actors(a, AuditAction::LeaveDateSet).await?,
        vec![Some(pen.id), Some(later_bestuur.id)]
    );
    // The database refuses a confirmation by the proposer, whoever writes it.
    let soon = later(5);
    let own = a
        .scope(async || {
            db::query!(
                "INSERT INTO leave_proposals (leaves_on, proposed_by, confirmed_by, confirmed_at)
                 VALUES ({soon}, {pen.id}, {pen.id}, now())"
            )
            .insert()
            .await
        })
        .await;
    assert!(db::is_check_violation(&own.unwrap_err()));

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_and_the_bestuur_propose_confirm_and_withdraw(app: Application) -> laravel::Result<()> {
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
    leave(&app, a, &bestuur, later(10), true).await.assert_redirect();
    for user in &others {
        leave(&app, a, user, later(10), true).await.assert_forbidden();
        confirm(&app, a, user, true).await.assert_forbidden();
        withdraw(&app, a, user).await.assert_forbidden();
    }
    assert_eq!(leaves_on(a).await?, None);
    // A penningmeester of B signed in to B proposes B's date only, and confirms none of A.
    leave(&app, b, &pen_b, later(5), true).await.assert_redirect();
    confirm(&app, b, &pen_b, true).await.assert_not_found();
    let bestuur_b = b.scope(async || bestuurslid(&pen_b, "Bestuurslid B").await).await?;
    confirm(&app, b, &bestuur_b, true).await.assert_redirect();
    assert_eq!((leaves_on(a).await?, leaves_on(b).await?), (None, Some(later(5))));
    withdraw(&app, b, &pen_b).await.assert_redirect();
    assert!(
        a.scope(async || LeaveProposal::open(a).await).await?.is_some(),
        "B withdraws nothing of A"
    );

    Ok(())
}

// NOTE: verwerkersovereenkomst art. 15 lid 4: after the end date everything stays readable and the
// export downloads for 30 days, but nothing changes; art. 15 lid 2: a passed date no longer moves.
#[laravel::test]
async fn after_the_end_date_the_vereniging_reads_only(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let bestuur = a.scope(async || bestuurslid(&pen, "Bestuurslid").await).await?;
    set_end_date(&app, a, &pen, &bestuur, later(0)).await;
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
    let moved = a
        .scope(async || Vereniging::propose_leaving(&pen, later(10)).await)
        .await;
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

// NOTE: decision on #104 (2026-12-18): the bestuur withdraws the end date until that day; from the
// day after, the read-only days run and nothing withdraws it.
#[laravel::test]
async fn the_bestuur_withdraws_the_end_date_until_that_day(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let bestuur = a.scope(async || bestuurslid(&pen, "Bestuurslid").await).await?;
    withdraw(&app, a, &bestuur).await.assert_not_found();

    leave(&app, a, &pen, later(3), true).await.assert_redirect();
    withdraw(&app, a, &bestuur).await.assert_redirect();
    assert!(a.scope(async || LeaveProposal::open(a).await).await?.is_none());
    confirm(&app, a, &bestuur, true).await.assert_not_found();

    set_end_date(&app, a, &pen, &bestuur, later(0)).await;
    withdraw(&app, a, &bestuur).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, None, "withdrawn on the end date itself");
    assert_eq!(
        actors(a, AuditAction::LeaveDateWithdrawn).await?,
        vec![Some(bestuur.id), Some(bestuur.id)]
    );

    set_end_date(&app, a, &pen, &bestuur, later(0)).await;
    app.travel(1.day());
    withdraw(&app, a, &bestuur).await.assert_forbidden();
    assert_eq!(leaves_on(a).await?, Some(later(-1)));
    let withdrawn = a.scope(async || Vereniging::withdraw_leaving(&bestuur).await).await;
    assert!(matches!(
        withdrawn.as_ref().err().and_then(|error| error.downcast_ref()),
        Some(LeaveError::Passed)
    ));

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
    let config = laravel::config();
    let token = config.section::<app::config::services::OpenBao>().token.clone();
    let gone: VerenigingId = 987_654_321_012.into();

    encryption::delete_key(gone, &token).await
}

// NOTE: docs/ARCHITECTURE.md 4.11 and 4.14, verwerkersovereenkomst art. 16: a person starts the
// deletion after the 30 days, never while an order to preserve data runs; the key goes first, then
// every row and document, and nothing of another vereniging changes.
#[laravel::test]
async fn the_team_deletes_a_vereniging_that_left_key_first_and_keeps_nothing(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "the_team_deletes_a_vereniging_that_left", 4, &[], async |own| {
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
        // It left 40 days ago, so the admin record made now comes after its end date.
        own.travel((-40).days());
        gone.scope(async || {
            Vereniging::propose_leaving(&bestuur, later(0)).await?;
            Vereniging::confirm_leaving(&pen).await
        })
        .await?;
        own.command_args(["vereniging:delete", &gone.to_string()])
            .await
            .assert_failed();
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
        // A suspension of each vereniging, with its reason beside the chain.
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
        let token = own.config().section::<app::config::services::OpenBao>().token.clone();
        let id = gone.to_string();
        let question = format!("Did you check that no order to preserve data runs for vereniging `{gone}`?");

        own.command_args(["vereniging:delete", &id]).await.assert_failed();
        db::using_connection(ADMIN_CONNECTION, async {
            db::query!(
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('synthetic-sub', 'bestuur', 'deletion_started', {gone})"
            )
            .statement()
            .await
        })
        .await?;
        own.command_args(["vereniging:delete", &id])
            .expects_confirmation(&question, false)
            .await
            .assert_failed();
        assert!(
            gone.scope(async || Vereniging::find(gone).await).await?.is_some(),
            "a hold keeps it"
        );

        own.command_args(["vereniging:delete", &id])
            .expects_confirmation(&question, true)
            .expects_password(
                "The one-off OpenBao token that may delete this vereniging's key",
                &token,
            )
            .await
            .assert_successful();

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
        assert_eq!(broken_links().await?, Some(0), "the admin chain stays whole");
        // NOTE: decision on #104 (2026-12-18): the bestuur of the day the end date was set and the
        // address of the signup hear it once the backups expired, 35 days on.
        mail.assert_queued_times::<DeletionConfirmedMail>(2);
        for address in ["pen@example.test", "bestuur@example.test"] {
            mail.assert_queued_to::<DeletionConfirmedMail>(address);
        }
        own.command_args(["audit:verify", &kept.to_string()])
            .await
            .assert_successful();

        Ok(())
    })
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
            .delay(35.days())
            .await?;
        let payloads = db::query!("SELECT payload FROM jobs").select_as::<String>().await?;
        assert_eq!(payloads.len(), 1, "the mail waits in the queue");
        assert!(
            !payloads[0].contains("weg@example.test") && !payloads[0].contains("Synthetische"),
            "the queue holds the address encrypted"
        );

        db::query!("UPDATE jobs SET available_at = now() - interval '1 minute'")
            .statement()
            .await?;
        own.command("queue:work --stop-when-empty").await.assert_successful();

        for table in ["jobs", "failed_jobs"] {
            let left = db::table(table).count().await?;
            assert_eq!(left, 0, "{table} keeps no address once the mail is sent");
        }

        Ok(())
    })
    .await
}

// NOTE: deploy/hetzner/opencash-key-delete.hcl: the app's token never deletes a key, so a founding
// that fails asks the person for the one-off token and deletes the key it made for nothing.
#[laravel::test]
async fn a_failed_founding_deletes_the_key_it_made(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_failed_founding_deletes_its_key", 1, &[], async |own| {
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        let failed = start + 1;
        let bao = own.config().section::<app::config::services::OpenBao>().clone();

        // A first boekjaar that ends in the middle of a month is refused after the key was made.
        own.command_args([
            "vereniging:create",
            "Mis",
            "Pen",
            "pen@example.test",
            "2026-11-14",
            "--first-ends-on",
            "2027-08-15",
        ])
        .expects_password(
            format!("The one-off OpenBao token that may delete the key `vereniging-{failed}`"),
            &bao.token,
        )
        .await
        .assert_failed();

        let key = client::get(format!("{}/v1/transit/keys/vereniging-{failed}", bao.address))
            .token(&bao.token)
            .await?;
        assert_eq!(key.status().as_u16(), 404, "no orphan key stays behind");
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
        // Lifts a preservation order, a line in the admin chain.
        "/admin/verenigingen/{admin_vereniging}/hold",
        "/admin/verenigingen/{admin_vereniging}/suspension",
        // A payment recorded in error in the register of payments to people, which books nothing.
        "/betalingen-aan-personen/{betaling}",
        // A read-in XAF before its confirmation, which books nothing; the database keeps a confirmed one.
        "/beginbalans/xaf",
        "/boekingen/concepten/{concept}",
        // Stopping a recurring booking, which keeps every entry it was booked as.
        "/boekingen/terugkerend/{recurring}",
        // The Congressus API key, which is no bookkeeping.
        "/integrations/congressus",
        // The Mollie connection, whose tokens are no bookkeeping.
        "/integrations/mollie",
        "/kostenplaatsen/{kostenplaats}",
        "/sessions",
        "/sessions/others",
        "/settings/btw/aangiften/{aangifte}",
        "/settings/sign-in/domains/{domain}",
        "/settings/sign-in/issuer",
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
    set_end_date(&app, a, &pen, &bestuur, end).await;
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
