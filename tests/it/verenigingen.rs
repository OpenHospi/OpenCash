// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::BTreeMap;

use app::encryption;
use app::models::{
    Account, Boekjaar, Grant, Invitation, InvitationError, Kostenplaats, Kostenplaatsgroep, LedgerPolicy, Length,
    Person, Role, RoleKind, User, UserId, Vereniging, VerenigingId,
};
use laravel::auth::Authorizable;
use laravel::config::database::{ConnectionConfig, Source};
use laravel::db::{self, DatabaseError, DatabaseManager};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use laravel::validation::invalid;

use super::database::with_own_database;

const ALV: Date = date(2026, 10, 1);
/// A value of the shape the database takes for an encrypted field.
const CHANGED: [u8; 29] = [1; 29];

/// Creates a vereniging through the console command and returns its penningmeester.
pub(crate) async fn vereniging(app: &Application, name: &str) -> laravel::Result<(VerenigingId, User)> {
    app.command_args(["vereniging:create", name, "Pen", "pen@example.test", "2026-09-01"])
        .await
        .assert_successful();
    let id = db::query!("SELECT last_value FROM verenigingen_id_seq")
        .scalar::<VerenigingId>()
        .await?
        .expect("a sequence has a value");
    let user = id
        .scope(async || {
            let user = User::query().first_or_fail().await?;
            accepted(user.id).await?;
            Ok(user)
        })
        .await?;

    Ok((id, user))
}

/// Accepts the latest invitation of `user` as the first passkey does, in the current vereniging.
pub(crate) async fn accepted(user: UserId) -> laravel::Result<Option<Role>> {
    Invitation::query()
        .filter(Invitation::user_id.eq(user))
        .order_by(Invitation::id.desc())
        .first_or_fail()
        .await?
        .accept()
        .await
}

/// Gives a member of the current vereniging a role the way the app does: `actor` invites the
/// address into it, and the member accepts.
pub(crate) async fn give_role(actor: &User, user: UserId, grant: Grant) -> laravel::Result<Role> {
    let person = User::find_or_fail(user).await?.person().await?;
    Invitation::send(actor, &person, Some(grant)).await?;

    accepted(user).await?.or_abort(500)
}

/// Registers a user in the current vereniging.
pub(crate) async fn member(name: &str) -> laravel::Result<User> {
    let vereniging = db::query!("SELECT current_vereniging()")
        .scalar::<VerenigingId>()
        .await?
        .or_abort(500)?;

    User::register(vereniging, name, &format!("{name}@example.test")).await
}

async fn count(table: &str) -> laravel::Result<u64> {
    db::table(table).count().await
}

pub(crate) fn assert_forbidden<T: std::fmt::Debug>(result: laravel::Result<T>) {
    assert_eq!(result.unwrap_err().status(), 403);
}

#[laravel::test]
async fn the_command_creates_a_vereniging_with_its_penningmeester(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        assert_eq!(Vereniging::find_or_fail(id).await?.name, "Synthetica");
        assert_eq!(pen.person().await?.email, "pen@example.test");
        let role = pen.role().await?.expect("a role");
        assert_eq!(role.kind, RoleKind::Penningmeester);
        assert!(pen.can(LedgerPolicy::book, ()).await?);

        Ok(())
    })
    .await
}

// NOTE: decision on #709 (2026-12-18): no address names a vereniging, so it has no slug and no row
// is shown by one before sign-in.
#[laravel::test]
async fn no_vereniging_has_a_slug_or_a_row_shown_before_sign_in(_app: Application) -> laravel::Result<()> {
    let columns = db::query!(
        "SELECT count(*) FROM information_schema.columns WHERE table_name = 'verenigingen' AND column_name = 'slug'"
    )
    .scalar::<i64>()
    .await?;
    let policies =
        db::query!("SELECT count(*) FROM pg_policies WHERE tablename = 'verenigingen' AND policyname = 'sign_in'")
            .scalar::<i64>()
            .await?;
    assert_eq!((columns, policies), (Some(0), Some(0)));

    Ok(())
}

#[laravel::test]
async fn a_vereniging_cannot_read_or_change_another(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let feest_b = b.scope(async || Kostenplaats::seed(b, 200, "Feest").await).await?;

    a.scope(async || {
        assert!(Vereniging::find(b).await?.is_none());
        assert!(User::find(pen_b.id).await?.is_none());
        assert!(Kostenplaats::find(feest_b.id).await?.is_none());
        assert_eq!(update!(User::query() { name: CHANGED.to_vec() }).await?, 1);
        assert_eq!(
            Kostenplaats::query()
                .filter(Kostenplaats::id.eq(feest_b.id))
                .delete()
                .await?,
            0
        );
        assert!(pen_b.role().await?.is_none());
        // B's vereniging is not found from A, so B's penningmeester invites nobody here.
        let person = Person {
            name: "Noor".to_owned(),
            email: "noor@example.test".to_owned(),
        };
        let invited = Invitation::send(&pen_b, &person, Some(Grant::Bestuur)).await;
        assert_eq!(invited.unwrap_err().status(), 404);
        assert_eq!(Invitation::query().count().await?, 1, "only A's own first invitation");

        Ok(())
    })
    .await?;
    let smuggled = a
        .scope(async || {
            create!(Kostenplaats {
                number: 200,
                name: CHANGED.to_vec(),
                vereniging_id: b
            })
            .await
        })
        .await;
    assert!(smuggled.unwrap_err().to_string().contains("row-level security"));

    b.scope(async || {
        assert_eq!(User::find_or_fail(pen_b.id).await?.person().await?.name, "Pen");
        assert_eq!(count("kostenplaatsen").await?, 2, "Algemeen and Feest");

        Ok(())
    })
    .await
}

// NOTE: owner decision 2026-12-16: an inactive kostenplaats leaves the booking selects and can be
// made active again; Algemeen stays active.
#[laravel::test]
async fn a_kostenplaats_starts_active_and_algemeen_stays_active(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;

    a.scope(async || {
        let algemeen = Kostenplaats::query()
            .filter(Kostenplaats::standard.eq(true))
            .first_or_fail()
            .await?;
        assert!(algemeen.active);
        assert_eq!(algemeen.number, 100);
        let borrel = Kostenplaats::seed(a, 210, "Borrel").await?;
        assert!(borrel.active);

        let borrel_only = Kostenplaats::query().filter(Kostenplaats::id.eq(borrel.id));
        assert_eq!(update!(borrel_only { active: false }).await?, 1);
        assert!(!Kostenplaats::find_or_fail(borrel.id).await?.active);
        let borrel_only = Kostenplaats::query().filter(Kostenplaats::id.eq(borrel.id));
        assert_eq!(update!(borrel_only { active: true }).await?, 1);
        assert!(Kostenplaats::find_or_fail(borrel.id).await?.active);

        Ok(())
    })
    .await?;

    let refused = a
        .scope(async || update!(Kostenplaats::query().filter(Kostenplaats::standard.eq(true)) { active: false }).await)
        .await
        .unwrap_err();
    assert!(db::is_check_violation(&refused), "{refused}");
    assert!(
        refused.to_string().contains("kostenplaatsen_standard_active"),
        "{refused}"
    );

    Ok(())
}

// NOTE: every result line without a kostenplaats falls back to the standard one (#196).
#[laravel::test]
async fn the_standard_kostenplaats_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;

    let refused = a
        .scope(async || {
            Kostenplaats::query()
                .filter(Kostenplaats::standard.eq(true))
                .delete()
                .await
        })
        .await
        .unwrap_err();
    let constraint = refused
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .and_then(|server| server.constraint.as_deref());
    assert_eq!(constraint, Some("kostenplaatsen_standard_kept"), "{refused}");
    a.scope(async || {
        let algemeen = Kostenplaats::query()
            .filter(Kostenplaats::standard.eq(true))
            .first_or_fail()
            .await?;
        assert_eq!(algemeen.decrypt_name().await?, "Algemeen");
        let borrel = Kostenplaats::seed(a, 210, "Borrel").await?;
        let borrel_only = Kostenplaats::query().filter(Kostenplaats::id.eq(borrel.id));
        assert_eq!(borrel_only.delete().await?, 1, "an unused kostenplaats can go");

        Ok(())
    })
    .await
}

fn constraint(error: &laravel::Error) -> Option<&str> {
    error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .and_then(|server| server.constraint.as_deref())
}

// NOTE: every result line without a kostenplaats falls back to the standard one, so a vereniging
// keeps exactly one (#199).
#[laravel::test]
async fn the_standard_flag_is_neither_cleared_nor_moved(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let borrel = a.scope(async || Kostenplaats::seed(a, 210, "Borrel").await).await?;

    let cleared = a
        .scope(async || {
            update!(Kostenplaats::query().filter(Kostenplaats::standard.eq(true)) { standard: false }).await
        })
        .await
        .unwrap_err();
    assert_eq!(constraint(&cleared), Some("kostenplaatsen_standard_kept"), "{cleared}");

    let moved = a
        .scope(async || {
            let borrel = borrel.id;
            db::query!("UPDATE kostenplaatsen SET standard = (id = {borrel})")
                .update()
                .await
        })
        .await
        .unwrap_err();
    assert_eq!(constraint(&moved), Some("kostenplaatsen_standard_kept"), "{moved}");

    let doubled = a
        .scope(async || update!(Kostenplaats::query().filter(Kostenplaats::id.eq(borrel.id)) { standard: true }).await)
        .await
        .unwrap_err();
    assert_eq!(constraint(&doubled), Some("kostenplaatsen_standard_kept"), "{doubled}");

    let second = a
        .scope(async || {
            let name = CHANGED.to_vec();
            db::query!("INSERT INTO kostenplaatsen (number, name, standard) VALUES (300, {name}, true)")
                .insert()
                .await
        })
        .await
        .unwrap_err();
    assert!(db::is_unique_violation(&second), "{second}");
    assert_eq!(constraint(&second), Some("kostenplaatsen_standard"), "{second}");

    a.scope(async || {
        let standard = Kostenplaats::query()
            .filter(Kostenplaats::standard.eq(true))
            .pluck(Kostenplaats::id)
            .await?;
        assert_eq!(standard.len(), 1);
        assert_ne!(standard[0], borrel.id);

        Ok(())
    })
    .await
}

/// The other tests run in one open transaction; this one commits, so the check runs at commit.
#[laravel::test]
async fn a_vereniging_without_a_standard_kostenplaats_is_refused_at_commit(app: Application) -> laravel::Result<()> {
    let c: VerenigingId = serde_json::from_str("3").expect("an id");

    with_own_database(
        &app,
        "a_vereniging_without_a_standard_kostenplaats_is_refused_at_commit",
        1,
        &[],
        async |_| {
            let refused = c
                .scope(async || {
                    db::query!("INSERT INTO verenigingen (id, name) VALUES (current_vereniging(), 'C')")
                        .insert()
                        .await
                })
                .await
                .unwrap_err();
            assert!(db::is_check_violation(&refused), "{refused}");
            assert_eq!(
                constraint(&refused),
                Some("kostenplaatsen_standard_exists"),
                "{refused}"
            );
            let stored = c.scope(async || db::table("verenigingen").count().await).await?;
            assert_eq!(stored, 0, "nothing of the refused vereniging is stored");

            Ok(())
        },
    )
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.1: names are encrypted under the vereniging's key (#196).
#[laravel::test]
async fn a_kostenplaats_name_is_stored_encrypted(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;

    a.scope(async || {
        let feest = Kostenplaats::seed(a, 200, "Feest").await?;
        let stored = db::query!("SELECT name FROM kostenplaatsen WHERE number = 200")
            .scalar::<Vec<u8>>()
            .await?
            .expect("a stored name");
        assert_eq!(stored[0], 1, "the algorithm id leads the ciphertext");
        assert!(!stored.windows(5).any(|bytes| bytes == b"Feest"), "no plaintext");
        assert_eq!(feest.decrypt_name().await?, "Feest");

        let algemeen = db::query!("SELECT name FROM kostenplaatsen WHERE standard")
            .scalar::<Vec<u8>>()
            .await?
            .expect("Algemeen");
        assert!(!algemeen.windows(8).any(|bytes| bytes == b"Algemeen"), "no plaintext");

        let moved = Kostenplaats {
            vereniging_id: b,
            ..feest
        };
        assert!(
            moved.decrypt_name().await.is_err(),
            "the name decrypts for its own vereniging only"
        );

        Ok(())
    })
    .await?;

    let plaintext = b"Gala".to_vec();
    let refused = a
        .scope(async || {
            db::query!("INSERT INTO kostenplaatsen (number, name) VALUES (300, {plaintext})")
                .insert()
                .await
        })
        .await
        .unwrap_err();
    assert!(db::is_check_violation(&refused), "{refused}");

    Ok(())
}

// NOTE: owner decision 2026-12-16: a kostenplaats has a three-digit number, unique in its
// vereniging, which the penningmeester may change.
#[laravel::test]
async fn a_kostenplaats_number_is_three_digits_and_unique_per_vereniging(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;

    a.scope(async || Kostenplaats::seed(a, 210, "Borrel").await).await?;
    let twice = a
        .scope(async || Kostenplaats::seed(a, 210, "Feest").await)
        .await
        .unwrap_err();
    assert!(db::is_unique_violation(&twice), "{twice}");
    let algemeen_again = a
        .scope(async || Kostenplaats::seed(a, 100, "Feest").await)
        .await
        .unwrap_err();
    assert!(db::is_unique_violation(&algemeen_again), "{algemeen_again}");

    for number in [99, 1000, -100] {
        let refused = a
            .scope(async || Kostenplaats::seed(a, number, "Feest").await)
            .await
            .unwrap_err();
        assert!(db::is_check_violation(&refused), "{number}: {refused}");
    }

    b.scope(async || {
        let borrel = Kostenplaats::seed(b, 210, "Borrel").await?;
        let borrel_only = Kostenplaats::query().filter(Kostenplaats::id.eq(borrel.id));
        assert_eq!(update!(borrel_only { number: 999 }).await?, 1);
        assert_eq!(Kostenplaats::find_or_fail(borrel.id).await?.number, 999);

        Ok(())
    })
    .await
}

// NOTE: owner decision 2026-12-16: "Is een commissie" only groups the overview.
#[laravel::test]
async fn a_kostenplaats_is_no_commissie_until_marked(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;

    a.scope(async || {
        assert!(!Kostenplaats::seed(a, 210, "Borrel").await?.is_commissie);
        let marked = create!(Kostenplaats {
            number: 220,
            name: CHANGED.to_vec(),
            is_commissie: true
        })
        .await?;
        assert!(Kostenplaats::find_or_fail(marked.id).await?.is_commissie);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_role_cannot_point_into_another_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (_, pen_b) = vereniging(&app, "B").await?;

    let granted = a
        .scope(async || {
            create!(Role {
                user_id: pen_b.id,
                kind: RoleKind::Bestuur,
                may_book: true
            })
            .await
        })
        .await;
    assert!(db::is_foreign_key_violation(&granted.unwrap_err()));
    let invited = a
        .scope(async || {
            create!(Invitation {
                user_id: pen_b.id,
                sent_by: pen_a.id,
                kind: None,
                appointed_on: None
            })
            .await
        })
        .await;
    assert!(db::is_foreign_key_violation(&invited.unwrap_err()));
    let through_the_app = a
        .scope(async || give_role(&pen_a, pen_b.id, Grant::Bestuur).await)
        .await;
    assert_eq!(through_the_app.unwrap_err().status(), 404);

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_a_role_kind_it_does_not_know(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;

    for kind in ["commissie_penningmeester", "commissielid", "lid"] {
        let refused = a
            .scope(async || {
                let user = member(kind).await?.id;
                db::query!("INSERT INTO roles (user_id, kind) VALUES ({user}, {kind})")
                    .statement()
                    .await
            })
            .await;
        let refused = refused.unwrap_err();
        assert!(db::is_check_violation(&refused), "{kind}: {refused}");
    }

    Ok(())
}

#[laravel::test]
async fn without_a_vereniging_every_tenant_table_is_empty(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        Kostenplaats::seed(a, 200, "Feest").await?;
        let names = BTreeMap::from([(200, "Feesten".to_owned())]);
        Kostenplaatsgroep::name_all(&pen, &names).await
    })
    .await?;

    for table in [
        "verenigingen",
        "data_keys",
        "users",
        "kostenplaatsen",
        "kostenplaatsgroepen",
        "roles",
        "accounts",
        "journal_entries",
        "journal_lines",
        "passkeys",
        "recovery_codes",
    ] {
        assert_eq!(count(table).await?, 0, "{table}");
    }
    assert_eq!(update!(User::query() { name: CHANGED.to_vec() }).await?, 0);
    let nobody = create!(User {
        name: CHANGED.to_vec(),
        email: CHANGED.to_vec(),
        email_index: vec![0; 32]
    })
    .await;
    assert!(nobody.is_err());
    assert!(a.scope(async || User::find(pen.id).await).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_nested_scope_gives_the_outer_one_its_vereniging_back(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;

    a.scope(async || {
        assert_eq!(
            b.scope(async || User::query().first_or_fail().await).await?.id,
            pen_b.id
        );
        assert_eq!(User::query().first_or_fail().await?.id, pen_a.id);
        assert!(b.scope(async || User::find_or_fail(pen_a.id).await).await.is_err());
        assert_eq!(User::query().first_or_fail().await?.id, pen_a.id);

        Ok(())
    })
    .await
}

#[db::seeder]
pub(crate) async fn two_verenigingen() -> laravel::Result<()> {
    for id in [1, 2] {
        db::transaction(async |_| {
            let id = id.to_string();
            db::query!("SELECT set_config('opencash.vereniging_id', {id}, true)")
                .statement()
                .await?;
            db::query!("INSERT INTO verenigingen (id, name) VALUES (current_vereniging(), 'V')")
                .insert()
                .await?;
            let vereniging = serde_json::from_str(&id).expect("an id");
            encryption::create_key(vereniging).await?;
            encryption::store_data_key(vereniging).await?;
            let pen = member("pen").await?;
            create!(Role {
                user_id: pen.id,
                kind: RoleKind::Penningmeester,
                may_book: true
            })
            .await?;
            Boekjaar::open_first(date(2026, 9, 1), Length::TwelveMonths).await?;
            Account::create_default(serde_json::from_str(&id).expect("an id")).await?;
            Kostenplaats::add_standard(serde_json::from_str(&id).expect("an id")).await
        })
        .await?;
    }
    // The seed picks its ids, so a vereniging founded after it takes the next free one.
    db::query!("SELECT setval('verenigingen_id_seq', 2)")
        .statement()
        .await?;

    Ok(())
}

/// Returns the credentials and the rest of the URL of the database this test borrowed.
pub(crate) async fn borrowed_database(app: &Application) -> laravel::Result<(String, String)> {
    let Source::Url(url) = &app.config().database.connections["postgres"].source else {
        panic!("DATABASE_URL is a URL");
    };
    let name = db::query!("SELECT current_database()::text").scalar::<String>().await?;
    let name = name.expect("a connection has a database");
    let (credentials, rest) = url.trim_start_matches("postgres://").split_once('@').expect("a user");
    let (server, path) = rest.split_once('/').expect("a database");
    let options = path.find('?').map_or("", |at| &path[at..]);

    Ok((credentials.to_owned(), format!("{server}/{name}{options}")))
}

/// The other tests run in one open transaction; this one commits on a real pool of one.
#[laravel::test]
async fn a_pooled_connection_forgets_the_vereniging(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_pooled_connection_forgets_the_vereniging", 1, &[], async |_| {
        let backend = async || db::query!("SELECT pg_backend_pid()").scalar::<i32>().await;
        let names = async || User::query().pluck(User::vereniging_id).await;
        let first = backend().await?;
        let [a, b]: [VerenigingId; 2] = ["1", "2"].map(|id| serde_json::from_str(id).expect("an id"));

        assert_eq!(a.scope(names).await?, [a]);
        assert_eq!(names().await?, []);
        assert_eq!(b.scope(names).await?, [b]);
        assert_eq!(names().await?, []);
        let failed = a.scope(async || Err::<(), _>(laravel::abort(500))).await;
        assert!(failed.is_err());
        assert_eq!(names().await?, []);
        assert_eq!(backend().await?, first, "the pool reused its one connection");

        Ok(())
    })
    .await
}

#[laravel::test]
async fn every_table_is_a_framework_table_or_forces_row_level_security(_app: Application) -> laravel::Result<()> {
    let open = db::query!(
        "SELECT c.relname::text FROM pg_class c
         WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
           AND NOT (c.relrowsecurity AND c.relforcerowsecurity
                    AND EXISTS (SELECT FROM pg_policy p WHERE p.polrelid = c.oid))
         ORDER BY 1"
    )
    .select_as::<String>()
    .await?;

    assert_eq!(
        open,
        [
            // The review's questions with their answers, the waiting logos and the admin user's
            // metadata views, which read through the owner's policies (ARCHITECTURE 4.1 and 4.3).
            "admin_document_storage",
            "admin_kvk_number_requests",
            "admin_logos",
            "admin_questions",
            "admin_takeover_requests",
            "admin_verenigingen",
            "cache",
            "cache_locks",
            "failed_jobs",
            "job_batch_jobs",
            "job_batches",
            "jobs",
            // The reports' view of the posted lines and the XAF history, which reads through the
            // policies of journal_lines and xaf_lines.
            "ledger_lines",
            "migrations",
            "refreshed_database",
            "sessions",
        ]
    );
    let invoker = db::query!(
        "SELECT c.relname::text FROM pg_class c
         WHERE c.relnamespace = 'public'::regnamespace AND c.relkind = 'v'
           AND 'security_invoker=true' = ANY (c.reloptions)
         ORDER BY 1"
    )
    .select_as::<String>()
    .await?;
    assert!(invoker.iter().any(|view| view == "ledger_lines"), "{invoker:?}");

    Ok(())
}

#[laravel::test]
async fn the_admin_role_reads_no_table(app: Application) -> laravel::Result<()> {
    let (_, database) = borrowed_database(&app).await?;
    let admin = app
        .resolve::<DatabaseManager>()
        .await
        .connect(ConnectionConfig::new(format!("postgres://opencash_admin@{database}")))?;
    for table in [
        "verenigingen",
        "data_keys",
        "users",
        "kostenplaatsen",
        "kostenplaatsgroepen",
        "roles",
        "accounts",
        "journal_entries",
        "journal_lines",
        "passkeys",
        "recovery_codes",
        "vereniging_logos",
        "documents",
        "boekjaren",
    ] {
        let refused = admin.table(table).count().await.unwrap_err();
        assert!(refused.to_string().contains("permission denied"), "{refused}");
    }

    let granted = db::query!(
        "SELECT c.relname::text FROM pg_class c
         WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
           AND (has_table_privilege('opencash_admin', c.oid, 'SELECT, INSERT, UPDATE, DELETE, TRUNCATE')
                OR has_any_column_privilege('opencash_admin', c.oid, 'SELECT, INSERT, UPDATE'))
         ORDER BY 1"
    )
    .select_as::<String>()
    .await?;
    // NOTE: docs/ARCHITECTURE.md 4.1 and 4.13: the metadata view, the admin audit log with the
    // reasons and the team's notices beside it, the review's questions with their answers (#556),
    // the logos that wait for a decision (#992), the platform's signup switch (#1159), the storage
    // per vereniging and boekjaar (#1165), the KvK numbers asked for later (#1205), nothing else.
    assert_eq!(
        granted,
        [
            "admin_audit_reasons",
            "admin_audit_records",
            "admin_document_storage",
            "admin_kvk_number_requests",
            "admin_logos",
            "admin_notices",
            "admin_questions",
            "admin_takeover_requests",
            "admin_verenigingen",
            "platform_settings"
        ]
    );

    Ok(())
}

#[laravel::test]
async fn only_the_bestuur_gives_roles(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let bestuurslid = member("bestuurslid").await?;
        give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
        let newcomer = member("newcomer").await?;

        for (name, grant) in [
            ("kascommissie", Grant::Kascommissie { appointed_on: ALV }),
            ("aspirant", Grant::AspirantPenningmeester),
        ] {
            let holder = member(name).await?;
            give_role(&bestuurslid, holder.id, grant).await?;
            assert_forbidden(give_role(&holder, newcomer.id, Grant::Bestuur).await);
            assert_forbidden(Role::propose_penningmeester(&holder, bestuurslid.id).await);
            assert_forbidden(Role::set_may_book(&holder, bestuurslid.id, true).await);
            assert_forbidden(Role::confirm_penningmeester(&holder, bestuurslid.id).await);
            assert_forbidden(give_role(&holder, newcomer.id, Grant::AspirantPenningmeester).await);
        }
        assert_forbidden(give_role(&newcomer, newcomer.id, Grant::Bestuur).await);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_bestuur_and_the_kascommissie_read_everything(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        for (name, grant) in [
            ("bestuurslid", Grant::Bestuur),
            ("kascommissie", Grant::Kascommissie { appointed_on: ALV }),
            ("aspirant", Grant::AspirantPenningmeester),
        ] {
            let holder = member(name).await?;
            let role = give_role(&pen, holder.id, grant).await?;
            assert!(holder.can(LedgerPolicy::view, ()).await?, "{name}");
            assert!(!holder.can(LedgerPolicy::book, ()).await?, "{name}");
            assert_eq!(role.appointed_on.is_some(), role.kind == RoleKind::Kascommissie);
        }
        assert!(pen.can(LedgerPolicy::view, ()).await?);

        Ok(())
    })
    .await
}

// NOTE: BW 2:48 lid 2: the members of the kascommissie "geen deel van het bestuur mogen uitmaken".
#[laravel::test]
async fn a_bestuurslid_cannot_join_the_kascommissie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let kascommissie = Grant::Kascommissie { appointed_on: ALV };
    let (bestuurslid, controller) = a
        .scope(async || {
            let (one, two) = (member("one").await?, member("two").await?);
            give_role(&pen, one.id, Grant::Bestuur).await?;
            give_role(&pen, two.id, kascommissie).await?;

            Ok((one.id, two.id))
        })
        .await?;

    for (user, grant, refusal) in [
        (pen.id, kascommissie, InvitationError::Bestuurslid),
        (bestuurslid, kascommissie, InvitationError::Bestuurslid),
        (controller, Grant::Bestuur, InvitationError::Taken),
    ] {
        let invited = a.scope(async || give_role(&pen, user, grant).await).await;
        let error = invited.unwrap_err();
        assert_eq!(
            error.downcast_ref::<InvitationError>().map(ToString::to_string),
            Some(refusal.to_string())
        );
        // The database refuses a second role of its own accord.
        let granted = a
            .scope(async || {
                create!(Role {
                    user_id: user,
                    kind: grant.kind(),
                    appointed_on: (grant.kind() == RoleKind::Kascommissie).then_some(ALV)
                })
                .await
            })
            .await;
        assert!(db::is_unique_violation(&granted.unwrap_err()));
    }

    Ok(())
}

#[laravel::test]
async fn the_aspirant_penningmeester_reads_and_never_books(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;
    let (aspirant, mut role) = a
        .scope(async || {
            let aspirant = member("aspirant").await?;
            let role = give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            assert_eq!(role.kind, RoleKind::AspirantPenningmeester);
            assert!(aspirant.can(LedgerPolicy::view, ()).await?);
            assert!(!aspirant.can(LedgerPolicy::book, ()).await?);

            assert_eq!(
                Role::set_may_book(&pen, aspirant.id, true).await.unwrap_err().status(),
                404
            );

            Ok((aspirant, role))
        })
        .await?;
    let twice = a.scope(async || accepted(aspirant.id).await).await;
    assert!(db::is_unique_violation(&twice.unwrap_err()));
    let booking = a.scope(async || update!(role { may_book: true }).await).await;
    assert!(db::is_check_violation(&booking.unwrap_err()));

    b.scope(async || {
        assert!(!aspirant.can(LedgerPolicy::view, ()).await?);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn who_may_book_decides_who_else_may(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let (one, two) = (member("one").await?, member("two").await?);
        give_role(&pen, one.id, Grant::Bestuur).await?;
        give_role(&pen, two.id, Grant::Kascommissie { appointed_on: ALV }).await?;

        assert_forbidden(Role::set_may_book(&one, one.id, true).await);
        assert_eq!(Role::set_may_book(&pen, two.id, true).await.unwrap_err().status(), 404);
        Role::set_may_book(&pen, one.id, true).await?;
        assert!(one.can(LedgerPolicy::book, ()).await?);
        Role::set_may_book(&pen, one.id, false).await?;
        assert!(!one.can(LedgerPolicy::book, ()).await?);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_second_bestuurslid_confirms_a_new_penningmeester(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let (one, two) = (member("one").await?, member("two").await?);
        give_role(&pen, one.id, Grant::Bestuur).await?;
        give_role(&pen, two.id, Grant::Bestuur).await?;
        let confirm = async |actor: &User, user: UserId| {
            Role::confirm_penningmeester(actor, user)
                .await
                .map_err(|error| error.status())
        };

        assert_eq!(confirm(&pen, one.id).await.unwrap_err(), 404, "nobody proposed yet");
        Role::propose_penningmeester(&two, one.id).await?;
        assert!(!one.can(LedgerPolicy::book, ()).await?, "a proposal gives no right");
        assert_eq!(
            confirm(&two, one.id).await.unwrap_err(),
            404,
            "the proposer is not a second"
        );
        assert!(confirm(&pen, one.id).await.is_ok());
        let role = one.role().await?.expect("a role");
        assert_eq!((role.kind, role.may_book), (RoleKind::Penningmeester, true));

        Ok(())
    })
    .await
}

/// Writes a kostenplaats in the request's vereniging, then refuses the input.
async fn write_then_refuse() -> laravel::Result<&'static str> {
    let vereniging = db::query!("SELECT current_vereniging()")
        .scalar::<VerenigingId>()
        .await?
        .or_abort(500)?;
    Kostenplaats::seed(vereniging, 990, "Half").await?;
    invalid!(name => "required");
}

fn with_refusing_route() -> Application {
    app::testing::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/test/write-then-refuse", write_then_refuse);
            });
        })
        .create()
}

#[laravel::test(app = with_refusing_route)]
async fn a_validation_redirect_rolls_the_request_back(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let now = laravel::now().timestamp();
    let signed_in = app::http::middleware::SignedIn {
        vereniging: a,
        at: now,
        seen: now,
    };

    app.post("/test/write-then-refuse")
        .acting_as(&pen)
        .with_session(serde_json::json!({ "signed_in": signed_in }))
        .from("/home")
        .await
        .assert_redirect_back_with_errors(&["name"]);

    let kept = a
        .scope(async || Kostenplaats::query().filter(Kostenplaats::number.eq(990)).count().await)
        .await?;
    assert_eq!(kept, 0);

    Ok(())
}
