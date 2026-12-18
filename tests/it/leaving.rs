// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Leaving OpenCash (docs/ARCHITECTURE.md 4.11; verwerkersovereenkomst art. 15 to 17): the bestuur's
//! own end date, the read-only days after it, and the deletion a person of the OpenCash team runs.

use std::collections::BTreeSet;

use app::config::database::ADMIN_CONNECTION;
use app::encryption;
use app::models::{
    AuditAction, AuditRecord, Grant, Kostenplaats, LeaveError, TENANT_TABLES, User, Vereniging, VerenigingId, today,
};
use laravel::db::{self, col};
use laravel::http::client;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use super::database::with_own_database;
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

// NOTE: verwerkersovereenkomst art. 15 lid 2 and 3: the bestuur picks the end date, today or later,
// and confirms that the vereniging keeps its administratie itself.
#[laravel::test]
async fn the_bestuur_sets_its_end_date_and_confirms_the_bewaarplicht(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let bestuur = a
        .scope(async || {
            let bestuur = member("Bestuurslid").await?;
            give_role(&pen, bestuur.id, Grant::Bestuur).await?;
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

    leave(&app, a, &bestuur, later(10), true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, Some(later(10)));
    leave(&app, a, &pen, later(0), true).await.assert_redirect();
    assert_eq!(leaves_on(a).await?, Some(later(0)), "the date moves until it passes");

    let audit = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::LeaveDateSet))
                .get()
                .await
        })
        .await?;
    assert_eq!(
        audit.iter().map(|record| record.actor_id).collect::<Vec<_>>(),
        vec![Some(bestuur.id), Some(pen.id)]
    );

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_and_the_bestuur_set_the_end_date(app: Application) -> laravel::Result<()> {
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

    for user in &others {
        leave(&app, a, user, later(10), true).await.assert_forbidden();
    }
    assert_eq!(leaves_on(a).await?, None);
    // A penningmeester of B signed in to B sets B's date only.
    leave(&app, b, &pen_b, later(5), true).await.assert_redirect();
    assert_eq!((leaves_on(a).await?, leaves_on(b).await?), (None, Some(later(5))));

    Ok(())
}

// NOTE: verwerkersovereenkomst art. 15 lid 4: after the end date everything stays readable and the
// export downloads for 30 days, but nothing changes; art. 15 lid 2: a passed date no longer moves.
#[laravel::test]
async fn after_the_end_date_the_vereniging_reads_only(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    leave(&app, a, &pen, later(0), true).await.assert_redirect();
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
    let moved = a.scope(async || Vereniging::leave(&pen, later(10)).await).await;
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
    assert_eq!(tables_with_a_vereniging().await?, known);

    Ok(())
}

#[laravel::test]
async fn deleting_a_key_that_is_gone_already_is_no_error(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let token = config.section::<app::config::services::OpenBao>().token.clone();
    let gone: VerenigingId = 987_654_321_012.into();

    encryption::delete_key(gone, &token).await
}

/// A vereniging id no other test uses, so deleting its Transit key touches no other test.
fn unique_id() -> i64 {
    let nanos = laravel::now().timestamp().as_nanosecond();
    i64::try_from(nanos % 1_000_000_000_000).expect("fits") + 1_000_000_000_000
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
        let pen = gone.scope(async || User::query().first_or_fail().await).await?;
        gone.scope(async || {
            accepted(pen.id).await?;
            Vereniging::leave(&pen, later(0)).await
        })
        .await?;
        storage::put(&format!("documents/{gone}/1/original"), b"sealed".to_vec()).await?;
        storage::put(&format!("bank_files/{gone}/1/original"), b"sealed".to_vec()).await?;
        let token = own.config().section::<app::config::services::OpenBao>().token.clone();
        let id = gone.to_string();
        let question = format!("Did you check that no order to preserve data runs for vereniging `{gone}`?");

        own.command_args(["vereniging:delete", &id]).await.assert_failed();
        own.travel(31.days());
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
        for table in TENANT_TABLES {
            let left = gone
                .scope(async || db::table(table).filter(col("vereniging_id").eq(gone)).count().await)
                .await?;
            assert_eq!(left, 0, "{table} keeps nothing of the vereniging");
        }
        assert!(gone.scope(async || Vereniging::find(gone).await).await?.is_none());
        assert!(!storage::exists(&format!("documents/{gone}/1/original")).await?);
        assert!(!storage::exists(&format!("bank_files/{gone}/1/original")).await?);
        assert!(kept.scope(async || Vereniging::find(kept).await).await?.is_some());
        own.command_args(["audit:verify", &kept.to_string()])
            .await
            .assert_successful();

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
        "/account/passkeys/{passkey}",
        "/admin/sign-in",
        "/admin/verenigingen/{admin_vereniging}/suspension",
        "/boekingen/concepten/{concept}",
        "/kostenplaatsen/{kostenplaats}",
        "/sessions",
        "/sessions/others",
        "/settings/sign-in/domains/{domain}",
        "/settings/sign-in/issuer",
        "/settings/users/{user}/role",
        "/sign-in",
        "/subkostenplaatsen/{subkostenplaats}",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(deleting, allowed, "{routes}");
}
