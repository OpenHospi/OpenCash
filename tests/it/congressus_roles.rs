// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Roles proposed from Congressus groups (#56), against a Congressus the HTTP fake plays with
//! synthetic answers shaped as the Congressus API v30 document: a mapped folder and group propose,
//! a person confirms or dismisses, and no membership grants a role by itself.

use app::config::services::OpenBao;
use app::mail::SendInvitation;
use app::models::{
    AuditAction, AuditRecord, CongressusRoleProposal, Invitation, ProposalOutcome, Role, RoleKind, User, VerenigingId,
};
use laravel::http::client::{self, Request};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const KEY: &str = "SyntheticCongressusKey01";
const PAGE: &str = "/settings/users/congressus-roles";

fn page(data: Value) -> Value {
    json!({ "data": data, "has_next": false, "has_prev": false, "next_num": null, "prev_num": null, "total": 0 })
}

fn membership(id: i64, member: i64, group: i64, function: &str, end: Option<&str>) -> Value {
    json!({ "id": id, "member_id": member, "group_id": group, "start": "2026-09-01", "end": end, "function": function })
}

fn member(id: i64, first: &str, email: &str) -> Value {
    json!({ "id": id, "first_name": first, "primary_last_name_main": "Synthetisch", "email": email })
}

/// Fakes Congressus with folder 5 ("Bestuur") holding group 50 ("Bestuur 26/27") and group 60
/// ("Kascommissie"). Group 50 has a new member, the aspirant as secretaris, the bestuurslid as
/// penningmeester and a membership that ended; group 60 has the lid and the bestuurslid.
fn congressus() -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with("api.congressus.nl/v30/vat-categories*", page(json!([])))
        .with(
            "api.congressus.nl/v30/group-folders*",
            page(json!([{ "id": 5, "name": "Bestuur", "breadcrumbs": "Bestuur", "slug": "bestuur" }])),
        )
        .with("api.congressus.nl/v30/groups/memberships*", |request: &Request| {
            let data = if request.url().contains("group_id=60") {
                json!([
                    membership(601, 25, 60, "Lid", None),
                    membership(602, 23, 60, "Lid", None),
                ])
            } else {
                json!([
                    membership(501, 21, 50, "Voorzitter", None),
                    membership(502, 22, 50, "Secretaris", None),
                    membership(503, 23, 50, "Penningmeester", None),
                    membership(504, 24, 50, "Voorzitter", Some("2026-01-31")),
                ])
            };
            client::response().json(page(data))
        })
        .with("api.congressus.nl/v30/groups*", |request: &Request| {
            let bestuur = json!({ "id": 50, "folder_id": 5, "name": "Bestuur 26/27", "slug": "bestuur-26-27" });
            let data = if request.url().contains("folder_id=5") {
                json!([bestuur])
            } else {
                json!([bestuur, { "id": 60, "folder_id": 9, "name": "Kascommissie", "slug": "kascommissie" }])
            };
            client::response().json(page(data))
        })
        .with(
            "api.congressus.nl/v30/members/21",
            member(21, "Nieuw", "nieuw@example.test"),
        )
        .with(
            "api.congressus.nl/v30/members/22",
            member(22, "Aspirant", "aspirant@example.test"),
        )
        .with(
            "api.congressus.nl/v30/members/23",
            member(23, "Bestuurslid", "bestuurslid@example.test"),
        )
        .with(
            "api.congressus.nl/v30/members/25",
            member(25, "Lid", "lid@example.test"),
        )
}

fn on_18_december(app: &Application) -> laravel::Result<()> {
    app.travel_to(date(2026, 12, 18).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    Ok(())
}

async fn connect(app: &Application, vereniging: VerenigingId, pen: &User) {
    as_user(
        app.post("/integrations/congressus").json(json!({ "key": KEY })),
        vereniging,
        pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
}

/// Maps folder 5 to the bestuur with "Penningmeester" as its function, and group 60 to the
/// kascommissie, then reads them.
async fn mapped(app: &Application, cast: &Cast) {
    connect(app, cast.id, &cast.pen).await;
    for body in [
        json!({ "folder_id": 5, "kind": "bestuur", "function": "penningmeester " }),
        json!({ "group_id": 60, "kind": "kascommissie" }),
    ] {
        as_user(app.post(PAGE).json(body), cast.id, &cast.pen)
            .await
            .assert_redirect_to(PAGE);
    }
    as_user(app.post(format!("{PAGE}/sync")), cast.id, &cast.pen)
        .await
        .assert_redirect_to(PAGE);
}

fn proposals(page: &TestResponse) -> Vec<Value> {
    page.assert_inertia()
        .prop("proposals")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The open proposal for `name` as `kind`.
fn proposal(page: &TestResponse, name: &str, kind: &str) -> i64 {
    proposals(page)
        .iter()
        .find(|row| row["name"] == name && row["kind"] == kind)
        .and_then(|row| row["id"].as_i64())
        .unwrap_or_else(|| panic!("a proposal of {name} as {kind}"))
}

fn confirm(id: i64) -> String {
    format!("/settings/users/role-proposals/{id}/confirmation")
}

fn dismiss(id: i64) -> String {
    format!("/settings/users/role-proposals/{id}/dismissal")
}

async fn actions(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.4 and ASVS 5.0 8.2.1: a group only proposes; a running membership of
// a mapped folder's group or a mapped group gives one proposal, unless the member holds the role.
#[laravel::test]
async fn mapped_groups_propose_roles_and_grant_none(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;

    let page = as_user(app.get(PAGE), cast.id, &cast.pen).await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/CongressusRoles")
        .has_count("mappings", 2)
        .equals("mappings.0.label", "Bestuur")
        .equals("mappings.0.folder", true)
        .equals("mappings.0.function", "penningmeester")
        .equals("mappings.1.label", "Kascommissie");
    let rows: Vec<(String, String, bool, bool)> = proposals(&page)
        .iter()
        .map(|row| {
            (
                row["name"].as_str().unwrap_or_default().to_owned(),
                row["kind"].as_str().unwrap_or_default().to_owned(),
                row["known"].as_bool().unwrap_or_default(),
                row["byEmail"].as_bool().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Nieuw Synthetisch".to_owned(), "bestuur".to_owned(), false, false),
            ("Aspirant Synthetisch".to_owned(), "bestuur".to_owned(), true, true),
            (
                "Bestuurslid Synthetisch".to_owned(),
                "penningmeester".to_owned(),
                true,
                true
            ),
            ("Lid Synthetisch".to_owned(), "kascommissie".to_owned(), true, true),
            (
                "Bestuurslid Synthetisch".to_owned(),
                "kascommissie".to_owned(),
                true,
                true
            ),
        ]
    );
    http.assert_sent(|request: &Request| {
        request.url().contains("/v30/groups?") && request.url().contains("folder_id=5")
    });
    http.assert_not_sent(|request: &Request| request.url().ends_with("/v30/members/24"));
    assert_eq!(cast.kind(&cast.lid).await?, None);
    assert_eq!(cast.kind(&cast.aspirant).await?, Some(RoleKind::AspirantPenningmeester));
    assert_eq!(cast.kind(&cast.bestuurslid).await?, Some(RoleKind::Bestuur));

    as_user(app.post(format!("{PAGE}/sync")), cast.id, &cast.pen)
        .await
        .assert_redirect_to(PAGE);
    assert_eq!(
        proposals(&as_user(app.get(PAGE), cast.id, &cast.pen).await).len(),
        5,
        "a second sync proposes nothing again"
    );

    Ok(())
}

// NOTE: decision 3 and 4 on #56 (2026-12-19): an unknown member is invited into the role, and a
// kascommissie role takes the membership's start as its ALV date unless the penningmeester changes it.
#[laravel::test]
async fn the_penningmeester_confirms_bestuur_and_kascommissie(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;
    let queue = queue::fake();
    let page = as_user(app.get(PAGE), cast.id, &cast.pen).await;

    for id in [
        proposal(&page, "Nieuw Synthetisch", "bestuur"),
        proposal(&page, "Aspirant Synthetisch", "bestuur"),
        proposal(&page, "Lid Synthetisch", "kascommissie"),
    ] {
        as_user(app.post(confirm(id)).json(json!({})), cast.id, &cast.pen)
            .await
            .assert_redirect_to(PAGE);
    }
    // NOTE: BW 2:48 lid 2: the kascommissie is no part of the bestuur.
    let refused = proposal(&page, "Bestuurslid Synthetisch", "kascommissie");
    as_user(app.post(confirm(refused)).json(json!({})), cast.id, &cast.pen)
        .await
        .assert_invalid_messages(&[("proposal", "bestuurslid")]);

    assert_eq!(cast.kind(&cast.aspirant).await?, Some(RoleKind::Bestuur));
    assert_eq!(cast.kind(&cast.lid).await?, None, "the role waits for the invitation");
    cast.id
        .scope(async || {
            let offered: Vec<(Option<RoleKind>, Option<laravel::time::civil::Date>)> = Invitation::query()
                .filter(Invitation::accepted_at.is_null())
                .order_by(Invitation::id)
                .get()
                .await?
                .into_iter()
                .map(|invitation| (invitation.kind, invitation.appointed_on))
                .collect();
            assert!(offered.contains(&(Some(RoleKind::Bestuur), None)));
            assert!(offered.contains(&(Some(RoleKind::Kascommissie), Some(date(2026, 9, 1)))));
            let index = User::index_of_congressus_member(cast.id, 21).await?;
            let nieuw = User::query()
                .filter(User::congressus_member_index.eq(index))
                .first_or_fail()
                .await?;
            assert_eq!(nieuw.person().await?.email, "nieuw@example.test");
            let lid = User::query().filter(User::id.eq(cast.lid.id)).first_or_fail().await?;
            assert!(
                lid.congressus_member_index.is_some(),
                "a confirmed match links the member id"
            );
            Ok(())
        })
        .await?;
    assert!(queue.pushed::<SendInvitation>().len() >= 2);
    assert_eq!(actions(cast.id, AuditAction::CongressusRoleConfirmed).await?, 3);
    assert_eq!(proposals(&as_user(app.get(PAGE), cast.id, &cast.pen).await).len(), 2);

    Ok(())
}

// NOTE: decision 1 on #56 (2026-12-19) and docs/ARCHITECTURE.md 4.5: the group's proposal is the
// first step, and a bestuurslid other than the one proposed confirms the penningmeester.
#[laravel::test]
async fn another_bestuurslid_confirms_the_penningmeester(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;
    let page = as_user(app.get(PAGE), cast.id, &cast.pen).await;
    let id = proposal(&page, "Bestuurslid Synthetisch", "penningmeester");

    for (actor, status) in [
        (&cast.bestuurslid, 403),
        (&cast.aspirant, 403),
        (&cast.kascommissie, 403),
        (&cast.lid, 403),
    ] {
        as_user(app.post(confirm(id)).json(json!({})), cast.id, actor)
            .await
            .assert_status(status);
    }
    assert_eq!(cast.kind(&cast.bestuurslid).await?, Some(RoleKind::Bestuur));

    as_user(app.post(confirm(id)).json(json!({})), cast.id, &cast.pen)
        .await
        .assert_redirect_to(PAGE);
    assert_eq!(cast.kind(&cast.bestuurslid).await?, Some(RoleKind::Penningmeester));
    assert_eq!(actions(cast.id, AuditAction::PenningmeesterConfirmed).await?, 1);
    let may_book = cast
        .id
        .scope(async || {
            Ok(Role::current()
                .filter(Role::user_id.eq(cast.bestuurslid.id))
                .first_or_fail()
                .await?
                .may_book)
        })
        .await?;
    assert!(may_book);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_maps_reads_and_decides_bestuur_proposals(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;
    let page = as_user(app.get(PAGE), cast.id, &cast.pen).await;
    let bestuur = proposal(&page, "Nieuw Synthetisch", "bestuur");
    let penningmeester = proposal(&page, "Bestuurslid Synthetisch", "penningmeester");

    as_user(app.get(PAGE), cast.id, &cast.bestuurslid)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canMap", false)
        .equals("canAppoint", true)
        .equals("sources", Value::Null);
    as_user(app.get(PAGE), cast.id, &cast.aspirant)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canAppoint", false);
    for outsider in [&cast.kascommissie, &cast.lid] {
        as_user(app.get(PAGE), cast.id, outsider).await.assert_forbidden();
    }
    for actor in [&cast.bestuurslid, &cast.aspirant, &cast.kascommissie, &cast.lid] {
        as_user(
            app.post(PAGE).json(json!({ "group_id": 50, "kind": "bestuur" })),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
        as_user(app.post(format!("{PAGE}/sync")), cast.id, actor)
            .await
            .assert_forbidden();
        as_user(app.post(confirm(bestuur)).json(json!({})), cast.id, actor)
            .await
            .assert_forbidden();
        as_user(app.post(dismiss(bestuur)), cast.id, actor)
            .await
            .assert_forbidden();
    }

    as_user(app.post(dismiss(penningmeester)), cast.id, &cast.aspirant)
        .await
        .assert_forbidden();
    as_user(app.post(dismiss(penningmeester)), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(PAGE);
    assert_eq!(actions(cast.id, AuditAction::CongressusRoleDismissed).await?, 1);
    as_user(app.post(format!("{PAGE}/sync")), cast.id, &cast.pen)
        .await
        .assert_redirect_to(PAGE);
    assert_eq!(proposals(&as_user(app.get(PAGE), cast.id, &cast.pen).await).len(), 4);
    let dismissed = cast
        .id
        .scope(async || {
            CongressusRoleProposal::query()
                .filter(CongressusRoleProposal::outcome.eq(ProposalOutcome::Dismissed))
                .count()
                .await
        })
        .await?;
    assert_eq!(dismissed, 1, "a dismissed proposal is not made again");

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_mapping_or_proposal(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;
    let page = as_user(app.get(PAGE), cast.id, &cast.pen).await;
    let id = proposal(&page, "Nieuw Synthetisch", "bestuur");
    let mapping = page
        .assert_inertia()
        .prop("mappings.0.id")
        .and_then(Value::as_i64)
        .unwrap_or_default();
    let (b, pen_b) = vereniging(&app, "B").await?;

    as_user(app.get(PAGE), b, &pen_b)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("mappings", 0)
        .has_count("proposals", 0)
        .equals("connected", false);
    as_user(app.post(confirm(id)).json(json!({})), b, &pen_b)
        .await
        .assert_not_found();
    as_user(app.post(dismiss(id)), b, &pen_b).await.assert_not_found();
    as_user(app.delete(format!("{PAGE}/{mapping}")), b, &pen_b)
        .await
        .assert_not_found();
    assert_eq!(proposals(&as_user(app.get(PAGE), cast.id, &cast.pen).await).len(), 5);

    Ok(())
}

#[laravel::test]
async fn removing_a_mapping_keeps_the_roles_it_led_to(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;
    let page = as_user(app.get(PAGE), cast.id, &cast.pen).await;
    let aspirant = proposal(&page, "Aspirant Synthetisch", "bestuur");
    as_user(app.post(confirm(aspirant)).json(json!({})), cast.id, &cast.pen)
        .await
        .assert_redirect_to(PAGE);
    let mapping = page
        .assert_inertia()
        .prop("mappings.0.id")
        .and_then(Value::as_i64)
        .unwrap_or_default();

    as_user(app.delete(format!("{PAGE}/{mapping}")), cast.id, &cast.pen)
        .await
        .assert_redirect_to(PAGE);
    as_user(app.get(PAGE), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .has_count("mappings", 1)
        .has_count("proposals", 2);
    assert_eq!(cast.kind(&cast.aspirant).await?, Some(RoleKind::Bestuur));
    assert_eq!(actions(cast.id, AuditAction::CongressusMappingRemoved).await?, 1);
    assert_eq!(actions(cast.id, AuditAction::CongressusMappingAdded).await?, 2);

    Ok(())
}

// NOTE: .claude/rules/reliability.md: an outage says so and proposes nothing.
#[laravel::test]
async fn an_unreachable_congressus_proposes_nothing(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let cast = Cast::new(&app, "A").await?;
    {
        let _http = congressus();
        connect(&app, cast.id, &cast.pen).await;
        as_user(
            app.post(PAGE).json(json!({ "group_id": 60, "kind": "kascommissie" })),
            cast.id,
            &cast.pen,
        )
        .await
        .assert_redirect_to(PAGE);
    }
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    let _down = client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with("api.congressus.nl/*", client::failed_connection());

    as_user(app.post(format!("{PAGE}/sync")), cast.id, &cast.pen)
        .await
        .assert_invalid_messages(&[("sync", "congressusUnreachable")]);
    as_user(app.get(PAGE), cast.id, &cast.pen)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("proposals", 0)
        .equals("error", "congressusUnreachable");

    Ok(())
}

const ALL: &str = "/settings/users/role-proposals/confirmation";

/// Confirms all as `actor` and returns how many were confirmed and how many stay open.
async fn confirm_all(app: &Application, cast: &Cast, actor: &User) -> (Value, Value) {
    let done = as_user(app.post(ALL), cast.id, actor).await;
    done.assert_redirect_to(PAGE);
    let page = as_user(app.get(PAGE).with_cookies_from(&done), cast.id, actor).await;
    let flash = page.assert_inertia().page().flash.clone();
    (flash["confirmed"].clone(), flash["open"].clone())
}

// NOTE: owner rule of 2026-12-19 (#935): the penningmeester confirms what they may decide in one
// action; a refusal of one proposal leaves it open, and each confirmation has its own audit record.
#[laravel::test]
async fn the_penningmeester_confirms_all_and_a_refused_one_stays_open(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;
    let queue = queue::fake();

    assert_eq!(confirm_all(&app, &cast, &cast.pen).await, (json!(4), json!(1)));
    assert_eq!(cast.kind(&cast.aspirant).await?, Some(RoleKind::Bestuur));
    assert_eq!(cast.kind(&cast.bestuurslid).await?, Some(RoleKind::Penningmeester));
    assert_eq!(cast.kind(&cast.lid).await?, None, "the role waits for the invitation");
    cast.id
        .scope(async || {
            let kascommissie = Invitation::query()
                .filter(Invitation::accepted_at.is_null() & Invitation::kind.eq(RoleKind::Kascommissie))
                .first_or_fail()
                .await?;
            assert_eq!(
                kascommissie.appointed_on,
                Some(date(2026, 9, 1)),
                "the membership's start"
            );
            Ok(())
        })
        .await?;
    assert!(queue.pushed::<SendInvitation>().len() >= 2);
    assert_eq!(actions(cast.id, AuditAction::CongressusRoleConfirmed).await?, 4);
    let left = proposals(&as_user(app.get(PAGE), cast.id, &cast.pen).await);
    assert_eq!(left.len(), 1);
    assert_eq!(
        (&left[0]["name"], &left[0]["kind"]),
        (&json!("Bestuurslid Synthetisch"), &json!("kascommissie"))
    );

    Ok(())
}

// NOTE: decision 1 on #56 (2026-12-19): a bestuurslid other than the one proposed confirms the
// penningmeester, so confirming all leaves out the own proposal.
#[laravel::test]
async fn confirming_all_leaves_out_the_own_appointment_and_what_the_role_may_not_decide(
    app: Application,
) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;

    assert_eq!(confirm_all(&app, &cast, &cast.bestuurslid).await, (json!(0), json!(0)));
    assert_eq!(cast.kind(&cast.bestuurslid).await?, Some(RoleKind::Bestuur));
    for actor in [&cast.aspirant, &cast.kascommissie, &cast.lid] {
        as_user(app.post(ALL), cast.id, actor).await.assert_forbidden();
    }
    assert_eq!(proposals(&as_user(app.get(PAGE), cast.id, &cast.pen).await).len(), 5);
    assert_eq!(actions(cast.id, AuditAction::CongressusRoleConfirmed).await?, 0);

    Ok(())
}

#[laravel::test]
async fn confirming_all_never_reaches_another_vereniging(app: Application) -> laravel::Result<()> {
    on_18_december(&app)?;
    let _http = congressus();
    let cast = Cast::new(&app, "A").await?;
    mapped(&app, &cast).await;
    let (b, pen_b) = vereniging(&app, "B").await?;

    as_user(app.post(ALL), b, &pen_b).await.assert_redirect_to(PAGE);
    assert_eq!(proposals(&as_user(app.get(PAGE), cast.id, &cast.pen).await).len(), 5);
    assert_eq!(cast.kind(&cast.bestuurslid).await?, Some(RoleKind::Bestuur));

    Ok(())
}
