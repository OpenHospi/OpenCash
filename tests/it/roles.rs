// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{
    AuditAction, AuditRecord, Grant, InvitationError, LedgerPolicy, Role, RoleKind, User, UserId, VerenigingId,
};
use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::time::civil::{Date, date};
use serde_json::json;

use crate::verenigingen::{accepted, give_role, member, vereniging};

const ALV: Date = date(2026, 10, 1);
const USERS: &str = "/settings/users";

/// Sends `request` as `user`, signed in to `vereniging` just now.
pub(crate) async fn as_user(request: TestRequest, vereniging: VerenigingId, user: &User) -> TestResponse {
    let now = laravel::now().timestamp();
    let signed_in = SignedIn {
        vereniging,
        at: now,
        seen: now,
    };

    request
        .acting_as(user)
        .with_session(json!({ "signed_in": signed_in }))
        .from(USERS)
        .await
}

fn role_of(user: UserId) -> String {
    format!("{USERS}/{user}/role")
}

/// A vereniging with its penningmeester and one holder of each other role, and a member without.
pub(crate) struct Cast {
    pub(crate) id: VerenigingId,
    pub(crate) pen: User,
    pub(crate) bestuurslid: User,
    pub(crate) kascommissie: User,
    pub(crate) aspirant: User,
    pub(crate) lid: User,
}

impl Cast {
    pub(crate) async fn new(app: &Application, name: &str) -> laravel::Result<Self> {
        let (id, pen) = vereniging(app, name).await?;
        id.scope(async || {
            let holder = async |name: &str, grant: Option<Grant>| -> laravel::Result<User> {
                let user = member(name).await?;
                if let Some(grant) = grant {
                    give_role(&pen, user.id, grant).await?;
                }
                Ok(user)
            };

            Ok(Self {
                id,
                bestuurslid: holder("bestuurslid", Some(Grant::Bestuur)).await?,
                kascommissie: holder("kascommissie", Some(Grant::Kascommissie { appointed_on: ALV })).await?,
                aspirant: holder("aspirant", Some(Grant::AspirantPenningmeester)).await?,
                lid: holder("lid", None).await?,
                pen: pen.clone(),
            })
        })
        .await
    }

    pub(crate) async fn kind(&self, user: &User) -> laravel::Result<Option<RoleKind>> {
        self.id
            .scope(async || Ok(user.role().await?.map(|role| role.kind)))
            .await
    }

    /// Tells for each user whether their sessions were ended.
    async fn ended(&self, users: &[&User]) -> laravel::Result<Vec<bool>> {
        self.id
            .scope(async || {
                let mut ended = Vec::with_capacity(users.len());
                for user in users {
                    let row = User::find(user.id).await?.expect("the user");
                    ended.push(row.sessions_ended_at.is_some());
                }
                Ok(ended)
            })
            .await
    }

    /// Every row the user ever held, current or ended.
    async fn rows(&self, user: &User) -> laravel::Result<Vec<Role>> {
        self.id
            .scope(async || {
                Role::query()
                    .filter(Role::user_id.eq(user.id))
                    .order_by(Role::id)
                    .get()
                    .await
            })
            .await
    }
}

#[laravel::test]
async fn the_settings_show_users_and_roles_to_the_bestuur_and_the_aspirant(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    for user in [&cast.pen, &cast.bestuurslid, &cast.aspirant] {
        as_user(app.get(USERS), cast.id, user)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Users")
            .has_count("people", 5)
            .equals("people.0.role", "penningmeester")
            .equals("people.0.email", "pen@example.test")
            .equals("people.4.role", "declaratieIndiener");
    }
    as_user(app.get(USERS), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .equals(
            "can",
            json!({ "change": true, "propose": true, "book": true, "configure": true }),
        );
    as_user(app.get(USERS), cast.id, &cast.aspirant)
        .await
        .assert_inertia()
        .equals(
            "can",
            json!({ "change": false, "propose": false, "book": false, "configure": false }),
        );
    for user in [&cast.kascommissie, &cast.lid] {
        as_user(app.get(USERS), cast.id, user).await.assert_forbidden();
    }
    app.get(USERS).await.assert_redirect_to("/sign-in");

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_changes_or_revokes_a_role(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let target = &cast.bestuurslid;

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(
            app.put(role_of(target.id))
                .form([("kind", "kascommissie"), ("appointed_on", "2026-10-01")]),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
        as_user(app.delete(role_of(target.id)), cast.id, actor)
            .await
            .assert_forbidden();
    }
    assert_eq!(cast.kind(target).await?, Some(RoleKind::Bestuur));
    assert_eq!(cast.rows(target).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_change_keeps_the_old_role_as_a_tombstone(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let target = &cast.bestuurslid;

    as_user(
        app.put(role_of(target.id))
            .form([("kind", "kascommissie"), ("appointed_on", "2026-10-01")]),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    let rows = cast.rows(target).await?;
    let [old, new] = rows.as_slice() else {
        panic!("two rows: {rows:?}");
    };
    assert_eq!((old.kind, old.ended_at.is_some()), (RoleKind::Bestuur, true));
    assert_eq!(
        (new.kind, new.appointed_on, new.ended_at),
        (RoleKind::Kascommissie, Some(ALV), None)
    );
    assert_eq!(new.replaces, Some(old.id));
    assert!(!cast.id.scope(async || target.can(LedgerPolicy::book, ()).await).await?);

    as_user(app.delete(role_of(target.id)), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(cast.kind(target).await?, None);
    let rows = cast.rows(target).await?;
    assert_eq!(rows.len(), 2, "a revoked role is never deleted");
    assert!(rows.iter().all(|row| row.ended_at.is_some()));

    cast.id
        .scope(async || {
            let records = AuditRecord::query()
                .filter(AuditRecord::action.is_in([AuditAction::RoleChanged, AuditAction::RoleRevoked]))
                .order_by(AuditRecord::id)
                .get()
                .await?
                .into_iter()
                .map(|record| (record.actor_id, record.action, record.subject_id))
                .collect::<Vec<_>>();
            let by = Some(cast.pen.id);
            assert_eq!(
                records,
                [
                    (by, AuditAction::RoleChanged, new.id),
                    (by, AuditAction::RoleRevoked, new.id)
                ]
            );

            Ok(())
        })
        .await
}

#[laravel::test]
async fn nobody_is_changed_into_the_penningmeester_or_into_the_kascommissie_without_an_alv(
    app: Application,
) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let target = &cast.aspirant;

    for (form, field) in [
        (vec![("kind", "penningmeester")], "kind"),
        (vec![("kind", "kascommissie")], "appointed_on"),
        (
            vec![("kind", "bestuur"), ("appointed_on", "2026-10-01")],
            "appointed_on",
        ),
    ] {
        as_user(app.put(role_of(target.id)).form(form), cast.id, &cast.pen)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }
    assert_eq!(cast.rows(target).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_last_penningmeester_is_never_revoked_or_changed_away(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    as_user(app.delete(role_of(cast.pen.id)), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["role"]);
    as_user(
        app.put(role_of(cast.pen.id)).form([("kind", "bestuur")]),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_back_with_errors(&["role"]);
    assert_eq!(cast.kind(&cast.pen).await?, Some(RoleKind::Penningmeester));
    assert_eq!(cast.rows(&cast.pen).await?.len(), 1);

    Ok(())
}

// NOTE: owner, 2026-12-19 (#989): the page offers no revoke the server would refuse, so the only
// penningmeester's row has none; the server's refusal stays for a forged request.
#[laravel::test]
async fn the_page_offers_a_revoke_only_where_the_server_accepts_it(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let revocable = |people: Vec<serde_json::Value>| -> Vec<(String, bool)> {
        people
            .iter()
            .map(|person| {
                (
                    person["email"].as_str().unwrap_or_default().to_owned(),
                    person["canRevoke"] == json!(true),
                )
            })
            .collect()
    };

    let page = as_user(app.get(USERS), cast.id, &cast.pen).await;
    page.assert_inertia()
        .satisfies("people", |people: Vec<serde_json::Value>| {
            revocable(people).iter().all(|(email, can)| {
                let holder = email != "pen@example.test" && email != "lid@example.test";
                *can == holder
            })
        });
    page.assert_inertia().equals("people.0.canRevoke", false);
    as_user(app.get(USERS), cast.id, &cast.aspirant)
        .await
        .assert_inertia()
        .satisfies("people", |people: Vec<serde_json::Value>| {
            revocable(people).iter().all(|(_, can)| !can)
        });

    as_user(app.delete(role_of(cast.pen.id)), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["role"]);
    assert_eq!(cast.kind(&cast.pen).await?, Some(RoleKind::Penningmeester));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: the vereniging always has a penningmeester; the database refuses
// a write that ends or removes the last one, whatever path it takes.
#[laravel::test]
async fn the_database_keeps_a_penningmeester(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let mut role = cast.id.scope(async || cast.pen.role().await?.or_abort(500)).await?;

    let ended = cast
        .id
        .scope(async || {
            update!(role {
                ended_at: laravel::now().timestamp()
            })
            .await
        })
        .await;
    assert!(db::is_check_violation(&ended.unwrap_err()));
    let demoted = cast
        .id
        .scope(async || {
            update!(role {
                kind: RoleKind::Bestuur
            })
            .await
        })
        .await;
    assert!(db::is_check_violation(&demoted.unwrap_err()));
    let deleted = cast
        .id
        .scope(async || Role::query().filter(Role::id.eq(role.id)).delete().await)
        .await;
    assert!(db::is_check_violation(&deleted.unwrap_err()));
    assert_eq!(cast.kind(&cast.pen).await?, Some(RoleKind::Penningmeester));

    Ok(())
}

#[laravel::test]
async fn an_ended_role_never_changes(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    cast.id
        .scope(async || Role::revoke(&cast.pen, cast.aspirant.id).await)
        .await?;
    let mut ended = cast.rows(&cast.aspirant).await?.remove(0);

    let changed = cast
        .id
        .scope(async || {
            update!(ended {
                kind: RoleKind::Bestuur
            })
            .await
        })
        .await;
    assert!(changed.unwrap_err().to_string().contains("never changes"));

    // The user may hold a role again, one at a time.
    cast.id
        .scope(async || give_role(&cast.pen, cast.aspirant.id, Grant::Bestuur).await)
        .await?;
    let twice = cast
        .id
        .scope(async || give_role(&cast.pen, cast.aspirant.id, Grant::Bestuur).await)
        .await;
    assert!(matches!(
        twice.unwrap_err().downcast_ref(),
        Some(InvitationError::Taken)
    ));
    let accepted_twice = cast.id.scope(async || accepted(cast.aspirant.id).await).await;
    assert!(db::is_unique_violation(&accepted_twice.unwrap_err()));

    Ok(())
}

// NOTE: BW 2:48 lid 2: a change into the kascommissie leaves the user one role, so nobody sits in
// the bestuur and the kascommissie at once.
#[laravel::test]
async fn a_change_keeps_one_role_per_user(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let kascommissie = Grant::Kascommissie { appointed_on: ALV };

    cast.id
        .scope(async || {
            Role::change(&cast.pen, cast.bestuurslid.id, kascommissie).await?;
            let current = Role::current()
                .filter(Role::user_id.eq(cast.bestuurslid.id))
                .count()
                .await?;
            assert_eq!(current, 1);
            assert_eq!(
                Role::change(&cast.pen, cast.lid.id, Grant::Bestuur)
                    .await
                    .unwrap_err()
                    .status(),
                404,
                "a member without a role gets one by invitation"
            );

            Ok(())
        })
        .await?;
    let second = cast
        .id
        .scope(async || give_role(&cast.pen, cast.bestuurslid.id, Grant::Bestuur).await)
        .await;
    assert!(matches!(
        second.unwrap_err().downcast_ref(),
        Some(InvitationError::Taken)
    ));
    let accepted_again = cast.id.scope(async || accepted(cast.bestuurslid.id).await).await;
    assert!(db::is_unique_violation(&accepted_again.unwrap_err()));

    Ok(())
}

#[laravel::test]
async fn two_bestuursleden_make_the_aspirant_penningmeester(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let proposal = format!("{USERS}/{}/penningmeester-proposal", cast.aspirant.id);
    let appointment = format!("{USERS}/{}/penningmeester", cast.aspirant.id);

    for actor in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(&proposal), cast.id, actor).await.assert_forbidden();
        as_user(app.post(&appointment), cast.id, actor).await.assert_forbidden();
    }
    as_user(app.post(&appointment), cast.id, &cast.pen)
        .await
        .assert_not_found();
    as_user(app.post(&proposal), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);
    as_user(app.post(&appointment), cast.id, &cast.bestuurslid)
        .await
        .assert_not_found();
    assert_eq!(cast.kind(&cast.aspirant).await?, Some(RoleKind::AspirantPenningmeester));

    as_user(app.post(&appointment), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(cast.kind(&cast.aspirant).await?, Some(RoleKind::Penningmeester));
    assert!(
        cast.id
            .scope(async || cast.aspirant.can(LedgerPolicy::book, ()).await)
            .await?
    );

    // The old penningmeester may now step down to the bestuur.
    as_user(
        app.put(role_of(cast.pen.id)).form([("kind", "bestuur")]),
        cast.id,
        &cast.aspirant,
    )
    .await
    .assert_redirect_to(USERS);
    assert_eq!(cast.kind(&cast.pen).await?, Some(RoleKind::Bestuur));

    Ok(())
}

#[laravel::test]
async fn who_books_lets_a_bestuurslid_book(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let right = format!("{USERS}/{}/booking-right", cast.bestuurslid.id);

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.put(&right).json(json!({ "may_book": true })), cast.id, actor)
            .await
            .assert_forbidden();
    }
    as_user(app.put(&right).form([("may_book", "1")]), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);
    assert!(
        cast.id
            .scope(async || cast.bestuurslid.can(LedgerPolicy::book, ()).await)
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn a_penningmeester_reaches_no_role_of_another_vereniging(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;

    as_user(
        app.put(role_of(a.bestuurslid.id)).form([("kind", "bestuur")]),
        b.id,
        &b.pen,
    )
    .await
    .assert_not_found();
    as_user(app.delete(role_of(a.bestuurslid.id)), b.id, &b.pen)
        .await
        .assert_not_found();
    as_user(
        app.post(format!("{USERS}/{}/penningmeester-proposal", a.bestuurslid.id)),
        b.id,
        &b.pen,
    )
    .await
    .assert_not_found();
    as_user(app.get(USERS), b.id, &b.pen)
        .await
        .assert_inertia()
        .has_count("people", 5)
        .satisfies("people", |people: Vec<serde_json::Value>| {
            people.iter().all(|person| person["id"] != json!(a.bestuurslid.id))
        });
    assert_eq!(a.rows(&a.bestuurslid).await?.len(), 1);

    Ok(())
}

// NOTE: ASVS 5.0 8.3.2, 7.4.1: a revoked or changed role ends every session of its holder at once,
// and only theirs; a refused change ends none (#414). `sign_in.rs` shows that an ended session
// opens no page and that the session check answers 401.
#[laravel::test]
async fn a_revoked_or_changed_role_ends_every_session_of_its_holder(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    as_user(app.delete(role_of(cast.kascommissie.id)), cast.id, &cast.bestuurslid)
        .await
        .assert_forbidden();
    as_user(app.delete(role_of(cast.pen.id)), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["role"]);
    assert_eq!(
        cast.ended(&[&cast.pen, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant])
            .await?,
        [false; 4]
    );

    as_user(
        app.put(role_of(cast.bestuurslid.id))
            .form([("kind", "kascommissie"), ("appointed_on", "2026-10-01")]),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    as_user(app.delete(role_of(cast.kascommissie.id)), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(
        cast.ended(&[&cast.bestuurslid, &cast.kascommissie, &cast.pen, &cast.aspirant])
            .await?,
        [true, true, false, false]
    );

    cast.id
        .scope(async || {
            let ended = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::SessionsEnded))
                .order_by(AuditRecord::id)
                .get()
                .await?
                .into_iter()
                .map(|record| (record.actor_id, record.subject_id))
                .collect::<Vec<_>>();
            let by = Some(cast.pen.id);
            assert_eq!(
                ended,
                [(by, cast.bestuurslid.id.into()), (by, cast.kascommissie.id.into())]
            );
            Ok(())
        })
        .await
}

// NOTE: ASVS 5.0 8.3.2: a new penningmeester signs in afresh to read with the new role (#414).
#[laravel::test]
async fn a_confirmed_penningmeester_signs_in_afresh(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let proposal = format!("{USERS}/{}/penningmeester-proposal", cast.aspirant.id);
    let appointment = format!("{USERS}/{}/penningmeester", cast.aspirant.id);

    as_user(app.post(&proposal), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(cast.ended(&[&cast.aspirant]).await?, [false]);
    as_user(app.post(&appointment), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(
        cast.ended(&[&cast.aspirant, &cast.bestuurslid, &cast.pen]).await?,
        [true, false, false]
    );

    Ok(())
}
