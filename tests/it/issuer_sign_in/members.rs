// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The member list is the access list (#995): the Congressus member sync makes relaties and users
//! without a role, who sign in through the vereniging's Congressus issuer by their member id, with
//! no invitation mail; leaving the chosen statuses or the switch "Leden mogen inloggen en
//! declaraties indienen" ends that access, and a role holder always signs in.

use app::mail::RecoveryCodeMail;
use app::models::{Admission, CongressusMemberChange, CongressusMemberSync, Passkey, Relatie, RelatieKind};

use super::*;

const KEY: &str = "SyntheticCongressusKey01";
const MEMBERS: &str = "/integrations/congressus/members";

fn page(data: Value) -> Value {
    json!({ "data": data, "has_next": false, "has_prev": false, "next_num": null, "prev_num": null, "total": 0 })
}

/// A member of status `status` from 2025-09-01, with a synthetic IBAN.
fn member(id: i64, first: &str, email: Option<&str>, status: i64) -> Value {
    let membership = json!({ "status_id": status, "name": "Lid", "member_from": "2025-09-01", "member_to": null, "archived": status == 3, "deceased": false });
    json!({
        "id": id, "username": format!("L{id}"), "first_name": first, "primary_last_name_main": "Synthetisch",
        "email": email, "bank_account": { "iban": "NL91 ABNA 0417 1643 00" },
        "status": membership, "statuses": [membership],
    })
}

/// The members Congressus lists, which a test changes between syncs.
type Listed = Arc<Mutex<Vec<Value>>>;

/// Fakes the issuer and Congressus: statuses Lid (1), Reünist (2) and the archived Oud-lid (3), the
/// members `listed` holds for any status filter, and each of them by id.
fn fake(idp: &Idp, listed: &Listed) -> client::HttpFake {
    let members = Arc::clone(listed);
    idp.fake(discovery())
        .with("api.congressus.nl/v30/vat-categories*", page(json!([])))
        .with(
            "api.congressus.nl/v30/webhooks*",
            json!({ "id": 1, "signing_secret": "synthetic" }),
        )
        .with(
            "api.congressus.nl/v30/member-statuses*",
            page(json!([
                { "id": 1, "name": "Lid", "archived": false, "deceased": false },
                { "id": 2, "name": "Reünist", "archived": false, "deceased": false },
                { "id": 3, "name": "Oud-lid", "archived": true, "deceased": false },
            ])),
        )
        .with("api.congressus.nl/v30/members*", move |request: &Request| {
            let members = members.lock().expect("the members");
            let one = request
                .url()
                .split("/v30/members/")
                .nth(1)
                .and_then(|rest| rest.split(['?', '/']).next())
                .and_then(|id| id.parse::<i64>().ok());
            match one {
                Some(id) => match members.iter().find(|member| member["id"] == id) {
                    Some(member) => client::response().json(member.clone()),
                    None => client::response().status(404).json(json!({ "message": "Not found" })),
                },
                None => client::response().json(page(Value::Array(members.clone()))),
            }
        })
}

fn listed(members: Vec<Value>) -> Listed {
    Arc::new(Mutex::new(members))
}

/// Connects the Congressus issuer and saves the API key for the vereniging; the syncs the save
/// queues are faked, so a test starts before the first sync.
async fn connected(app: &Application, vereniging: VerenigingId, pen: &User) {
    connect(app, vereniging, pen).await;
    let _queue = queue::fake();
    as_user(
        app.post("/integrations/congressus").json(json!({ "key": KEY })),
        vereniging,
        pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
}

async fn sync(vereniging: VerenigingId) -> laravel::Result<()> {
    CongressusMemberSync::run(vereniging).await.map(drop)
}

/// The user the sync keeps for Congressus member `member`, if any.
async fn synced(vereniging: VerenigingId, member: i64) -> laravel::Result<Option<User>> {
    vereniging
        .scope(async || {
            let index = User::index_of_congressus_member(vereniging, member).await?;
            User::query()
                .filter(User::congressus_member_index.eq(index))
                .first()
                .await
        })
        .await
}

async fn relatie(vereniging: VerenigingId, member: i64) -> laravel::Result<Option<Relatie>> {
    vereniging
        .scope(async || Relatie::for_member(vereniging, member).await)
        .await
}

// NOTE: decision on #995 (owner, 2026-12-19): the sync brings the members in without a mail; the
// default is every status that is neither archived nor deceased (Congressus API v30, `MemberStatus`).
#[laravel::test]
async fn the_sync_makes_relaties_and_users_without_a_role_or_a_mail(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![
        member(31, "Anna", Some("anna@example.test"), 1),
        member(32, "Bram", None, 2),
    ]);
    let http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    let queue = queue::fake();
    let mail = mail::fake();

    sync(a).await?;

    http.assert_sent(|request| {
        let url = request.url();
        url.contains("/v30/members?")
            && url.contains("status_id=1")
            && url.contains("status_id=2")
            && !url.contains("status_id=3")
    });
    assert!(queue.pushed::<SendInvitation>().is_empty());
    mail.assert_nothing_sent();
    let anna = synced(a, 31).await?.expect("a user for Anna");
    assert_eq!(anna.admitted_by, Admission::Congressus);
    assert!(anna.issuer_subject_index.is_none());
    let (person, role) = a.scope(async || Ok((anna.person().await?, anna.role().await?))).await?;
    assert_eq!(person.name, "Anna Synthetisch");
    assert_eq!(person.email, "anna@example.test");
    assert!(role.is_none());
    // A member without an address becomes a relatie only.
    assert!(synced(a, 32).await?.is_none());
    let relatie_anna = relatie(a, 31).await?.expect("Anna's relatie");
    let relatie_bram = relatie(a, 32).await?.expect("Bram's relatie");
    assert_eq!(relatie_anna.user_id, Some(anna.id));
    assert_eq!(relatie_anna.kind, RelatieKind::Lid);
    assert!(relatie_bram.user_id.is_none());
    let (number, iban) = a
        .scope(async || {
            Ok((
                relatie_anna.decrypt_member_number().await?,
                relatie_anna.decrypt_iban().await?,
            ))
        })
        .await?;
    assert_eq!(number.as_deref(), Some("L31"));
    assert_eq!(iban.as_deref(), Some("NL91ABNA0417164300"));

    // A second run changes nothing and writes no audit record.
    let before = a.scope(async || AuditRecord::query().count().await).await?;
    sync(a).await?;
    assert_eq!(a.scope(async || AuditRecord::query().count().await).await?, before);
    assert_eq!(users(a).await?, 2);

    Ok(())
}

// NOTE: ASVS 5.0 6.8.1 and the check on #995: a Congressus `sub` is the API member id, so the link
// is the member id, never the e-mail address.
#[laravel::test]
async fn a_synced_member_signs_in_through_the_issuer_by_the_member_id(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;

    sign_in(&app, &idp, "31", "anna@example.test")
        .await
        .assert_redirect_to("/home");

    let anna = synced(a, 31).await?.expect("Anna");
    assert!(anna.issuer_subject_index.is_some());
    assert_eq!(users(a).await?, 2);

    Ok(())
}

// NOTE: decision on #1091 (2026-12-20): Congressus keeps a synced member's name and e-mail
// address, so Profiel shows them read-only and refuses a change.
#[laravel::test]
async fn a_synced_member_changes_the_name_and_address_in_congressus(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let session = sign_in(&app, &idp, "31", "anna@example.test").await;

    let page = app.get("/account/profiel").with_cookies_from(&session).await;
    page.assert_inertia()
        .component("Account/Profiel")
        .equals("name", "Anna Synthetisch")
        .equals("email", "anna@example.test")
        .equals("synced", true)
        .equals("confirm", Value::Null)
        .equals("issuer", false);
    app.put("/account/profiel")
        .with_cookies_from(&page)
        .json(json!({ "name": "Anna" }))
        .await
        .assert_status(403);
    app.post("/account/e-mail")
        .with_cookies_from(&page)
        .json(json!({ "email": "anna@example.org" }))
        .await
        .assert_status(403);
    let anna = synced(a, 31).await?.expect("Anna");
    assert_eq!(a.scope(async || anna.person().await).await?.name, "Anna Synthetisch");
    assert!(anna.pending_email.is_none());

    Ok(())
}

#[laravel::test]
async fn a_subject_that_names_no_synced_member_is_not_invited(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let before = users(a).await?;

    // Another member id, and the address of a synced member, link nothing.
    let back = sign_in(&app, &idp, "99", "anna@example.test").await;
    assert_reason(&app, &back, "not_invited").await;
    let back = sign_in(&app, &idp, "not-a-number", "anna@example.test").await;
    assert_reason(&app, &back, "not_invited").await;
    assert_eq!(users(a).await?, before);

    Ok(())
}

// NOTE: decision on #995 (owner, 2026-12-19): a member who leaves the chosen statuses loses access by
// itself; the relatie and its bookings stay, marked inactive.
#[laravel::test]
async fn leaving_the_statuses_ends_access_and_keeps_the_relatie(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![
        member(31, "Anna", Some("anna@example.test"), 1),
        member(33, "Cas", Some("cas@example.test"), 1),
    ]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let session = sign_in(&app, &idp, "31", "anna@example.test").await;
    session.assert_redirect_to("/home");
    app.get("/home").with_cookies_from(&session).await.assert_ok();

    members.lock().expect("the members").retain(|member| member["id"] != 31);
    sync(a).await?;

    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");
    let back = sign_in(&app, &idp, "31", "anna@example.test").await;
    assert_reason(&app, &back, "no_access").await;
    assert!(synced(a, 31).await?.expect("Anna stays a user").left_at.is_some());
    assert!(relatie(a, 31).await?.expect("Anna's relatie stays").inactive);
    assert!(!relatie(a, 33).await?.expect("Cas").inactive);
    sign_in(&app, &idp, "33", "cas@example.test")
        .await
        .assert_redirect_to("/home");

    // Back in the statuses, back in.
    members
        .lock()
        .expect("the members")
        .push(member(31, "Anna", Some("anna@example.test"), 1));
    sync(a).await?;
    assert!(synced(a, 31).await?.expect("Anna").left_at.is_none());
    assert!(!relatie(a, 31).await?.expect("Anna's relatie").inactive);
    sign_in(&app, &idp, "31", "anna@example.test")
        .await
        .assert_redirect_to("/home");

    Ok(())
}

// NOTE: decision on #995 (owner, 2026-12-19): the switch is on by default; off, the sync keeps the
// relaties but no member without a role signs in, and members signed in lose access.
#[laravel::test]
async fn the_switch_is_on_by_default_and_off_ends_member_sessions_but_not_roles(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    let page = as_user(app.get("/settings/koppelingen/congressus"), a, &pen).await;
    assert_eq!(
        page.assert_inertia().prop("details").expect("details")["members"]["signIn"],
        true
    );
    sync(a).await?;
    let session = sign_in(&app, &idp, "31", "anna@example.test").await;
    session.assert_redirect_to("/home");

    let _queue = queue::fake();
    as_user(app.put(MEMBERS).json(json!({ "sign_in": false })), a, &pen)
        .await
        .assert_redirect_to("/settings/koppelingen/congressus");

    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");
    let back = sign_in(&app, &idp, "31", "anna@example.test").await;
    assert_reason(&app, &back, "no_access").await;
    as_user(app.get("/home"), a, &pen).await.assert_ok();

    // Off, a new member becomes a relatie only.
    members
        .lock()
        .expect("the members")
        .push(member(34, "Daan", Some("daan@example.test"), 1));
    sync(a).await?;
    assert!(relatie(a, 34).await?.is_some());
    assert!(synced(a, 34).await?.is_none());

    // A role holder admitted by the sync signs in while the switch is off.
    let anna = synced(a, 31).await?.expect("Anna");
    a.scope(async || give_role(&pen, anna.id, Grant::Bestuur).await.map(drop))
        .await?;
    sign_in(&app, &idp, "31", "anna@example.test")
        .await
        .assert_redirect_to("/home");

    // On again, the member signs in.
    as_user(app.put(MEMBERS).json(json!({ "sign_in": true })), a, &pen)
        .await
        .assert_redirect_to("/settings/koppelingen/congressus");
    sync(a).await?;
    assert!(synced(a, 34).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn chosen_statuses_replace_the_default(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    let _queue = queue::fake();

    as_user(
        app.put(MEMBERS).json(json!({ "sign_in": true, "statuses": [2] })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
    sync(a).await?;

    http.assert_sent(|request| request.url().contains("/v30/members?") && request.url().contains("status_id=2"));
    http.assert_not_sent(|request| request.url().contains("/v30/members?") && request.url().contains("status_id=1"));
    // An empty list is no choice.
    as_user(
        app.put(MEMBERS).json(json!({ "sign_in": true, "statuses": [] })),
        a,
        &pen,
    )
    .await
    .assert_invalid(&["statuses"]);

    Ok(())
}

// NOTE: ASVS 5.0 8.2.1: only the penningmeester changes the integration settings.
#[laravel::test]
async fn only_the_penningmeester_changes_the_member_settings(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(Vec::new());
    let _http = fake(&idp, &members);
    let cast = Cast::new(&app, "A").await?;
    connected(&app, cast.id, &cast.pen).await;
    let (b, other) = vereniging(&app, "B").await?;
    let _queue = queue::fake();

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.put(MEMBERS).json(json!({ "sign_in": false })), cast.id, user)
            .await
            .assert_forbidden();
    }
    // Another vereniging's penningmeester reaches only their own, which has no key.
    as_user(app.put(MEMBERS).json(json!({ "sign_in": false })), b, &other)
        .await
        .assert_not_found();
    let key = cast
        .id
        .scope(async || app::models::CongressusKey::of(cast.id).await)
        .await?
        .expect("A's key");
    assert!(key.members_sign_in);

    Ok(())
}

#[laravel::test]
async fn a_sync_keeps_to_its_own_vereniging(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;
    connected(&app, a, &pen).await;
    let before = users(b).await?;

    sync(a).await?;
    sync(b).await?;

    assert!(synced(a, 31).await?.is_some());
    assert!(synced(b, 31).await?.is_none());
    assert!(relatie(b, 31).await?.is_none());
    assert_eq!(users(b).await?, before);

    Ok(())
}

// NOTE: decision on #995 (owner, 2026-12-19): a role is given apart from the list, with one mail to
// make a passkey; the role is the member's once a passkey accepts it.
#[laravel::test]
async fn giving_a_synced_member_a_role_mails_one_invitation(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let cast = Cast::new(&app, "A").await?;
    connected(&app, cast.id, &cast.pen).await;
    sync(cast.id).await?;
    let anna = synced(cast.id, 31).await?.expect("Anna");
    let queue = queue::fake();

    as_user(
        app.put(format!("/settings/users/{}/role", anna.id))
            .json(json!({ "kind": "bestuur" })),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_forbidden();
    as_user(
        app.put(format!("/settings/users/{}/role", anna.id))
            .json(json!({ "kind": "bestuur" })),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to("/settings/users");

    assert_eq!(queue.pushed::<SendInvitation>().len(), 1);
    let (offer, role) = cast
        .id
        .scope(async || {
            let offer = Invitation::query()
                .filter(Invitation::user_id.eq(anna.id))
                .first_or_fail()
                .await?;
            Ok((offer.kind, anna.role().await?))
        })
        .await?;
    assert_eq!(offer, Some(RoleKind::Bestuur));
    assert!(role.is_none());

    Ok(())
}

// NOTE: decision on #995 (owner, 2026-12-19): a passkey is no way around the switch; a member the
// list admitted signs in with a passkey only while the switch admits them.
#[laravel::test]
async fn a_passkey_does_not_pass_the_switch(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let anna = synced(a, 31).await?.expect("Anna");
    let queue = queue::fake();
    a.scope(async || Invitation::from_console(&anna, Offer::Member, "test").await.map(drop))
        .await?;
    let link = sent_link(&app, &queue, "anna@example.test").await;
    let (enrolled, mut passkey) = crate::sign_in::enrolled(&app, &link).await;
    enrolled.assert_redirect();
    passkey.counter = 2;
    crate::sign_in::signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_authenticated();
    // NOTE: decision on #1350 (owner, 2026-12-21): the member list decides, never the time since the
    // issuer last vouched.
    app.travel((9 * 3600).seconds());
    passkey.counter = 3;
    let session = crate::sign_in::signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    session.assert_authenticated();
    app.get("/home").with_cookies_from(&session).await.assert_ok();

    as_user(app.put(MEMBERS).json(json!({ "sign_in": false })), a, &pen)
        .await
        .assert_redirect_to("/settings/koppelingen/congressus");

    passkey.counter = 4;
    crate::sign_in::signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_status(422)
        .assert_guest();

    Ok(())
}

// NOTE: #995 and #973 (owner, 2026-12-19): one relatie per member; a declaratie of a member whose
// relatie the sync made names that relatie.
#[laravel::test]
async fn a_member_s_first_declaratie_names_the_synced_relatie(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(32, "Bram", None, 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let synced = relatie(a, 32).await?.expect("Bram's relatie");
    let before = a.scope(async || Relatie::query().count().await).await?;

    let named = a
        .scope(async || {
            let mut bram = User::register(a, "Bram Synthetisch", "bram@example.test").await?;
            bram.keep_congressus_member(32).await?;
            Relatie::for_user(&pen, &bram).await
        })
        .await?;

    assert_eq!(named, synced.id);
    assert_eq!(a.scope(async || Relatie::query().count().await).await?, before);

    Ok(())
}

// NOTE: #1054 (owner, 2026-12-19): a member webhook call reads only the member it names, with one
// request, and keeps or ends that member's access as the full sync would.
#[laravel::test]
async fn a_member_change_reads_that_member_only(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![
        member(31, "Anna", Some("anna@example.test"), 1),
        member(33, "Cas", Some("cas@example.test"), 1),
    ]);
    let http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let is_congressus = |request: &Request| request.url().contains("api.congressus.nl");
    let before = http
        .recorded()
        .iter()
        .filter(|(request, _)| is_congressus(request))
        .count();

    members.lock().expect("the members")[0] = member(31, "Annabel", Some("anna@example.test"), 2);
    CongressusMemberChange::run(a, 31).await?;

    let read: Vec<String> = http
        .recorded()
        .iter()
        .filter(|(request, _)| is_congressus(request))
        .skip(before)
        .map(|(request, _)| request.url().to_owned())
        .collect();
    assert_eq!(read.len(), 1, "one request: {read:?}");
    assert!(read[0].contains("/v30/members/31"));
    let anna = relatie(a, 31).await?.expect("Anna's relatie");
    assert_eq!(
        a.scope(async || anna.decrypt_name().await).await?,
        "Annabel Synthetisch"
    );
    assert!(!anna.inactive);

    // Into the archived status: Anna leaves, Cas stays.
    members.lock().expect("the members")[0] = member(31, "Annabel", Some("anna@example.test"), 3);
    CongressusMemberChange::run(a, 31).await?;
    assert!(synced(a, 31).await?.expect("Anna stays a user").left_at.is_some());
    assert!(relatie(a, 31).await?.expect("Anna's relatie stays").inactive);
    assert!(synced(a, 33).await?.expect("Cas").left_at.is_none());
    assert!(!relatie(a, 33).await?.expect("Cas").inactive);

    // Back in a status that counts, back in.
    members.lock().expect("the members")[0] = member(31, "Annabel", Some("anna@example.test"), 1);
    CongressusMemberChange::run(a, 31).await?;
    assert!(synced(a, 31).await?.expect("Anna").left_at.is_none());

    // Removed from Congressus: Congressus answers 404 and Cas leaves.
    members.lock().expect("the members").retain(|member| member["id"] != 33);
    CongressusMemberChange::run(a, 33).await?;
    assert!(synced(a, 33).await?.expect("Cas stays a user").left_at.is_some());
    assert!(relatie(a, 33).await?.expect("Cas's relatie stays").inactive);
    assert!(synced(a, 31).await?.expect("Anna").left_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_member_change_keeps_to_the_chosen_statuses(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 2)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    assert!(synced(a, 31).await?.expect("Anna").left_at.is_none());
    // The full sync the change of settings queues stays on the fake queue.
    let _queue = queue::fake();
    as_user(
        app.put(MEMBERS).json(json!({ "sign_in": true, "statuses": [1] })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
    assert!(synced(a, 31).await?.expect("Anna").left_at.is_none());

    CongressusMemberChange::run(a, 31).await?;

    assert!(synced(a, 31).await?.expect("Anna stays a user").left_at.is_some());
    assert!(relatie(a, 31).await?.expect("Anna's relatie").inactive);

    Ok(())
}

#[laravel::test]
async fn a_member_change_keeps_to_its_own_vereniging(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (c, _) = vereniging(&app, "C").await?;
    connected(&app, a, &pen_a).await;
    connected(&app, b, &pen_b).await;
    sync(a).await?;
    sync(b).await?;
    let before = users(c).await?;

    members.lock().expect("the members").clear();
    CongressusMemberChange::run(a, 31).await?;
    // A vereniging without a key reads nothing and keeps nothing.
    CongressusMemberChange::run(c, 31).await?;

    assert!(synced(a, 31).await?.expect("Anna in A").left_at.is_some());
    assert!(synced(b, 31).await?.expect("Anna in B").left_at.is_none());
    assert!(!relatie(b, 31).await?.expect("Anna's relatie in B").inactive);
    assert!(relatie(c, 31).await?.is_none());
    assert_eq!(users(c).await?, before);

    Ok(())
}

// NOTE: #1054: the member sync runs in the vereniging's night slot, never all at midnight.
#[laravel::test]
async fn the_member_sync_is_queued_in_the_night_slot(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = fake(&idp, &listed(Vec::new()));
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    let queue = queue::fake();
    let slot = app::congressus::night_slot(a);

    for hour in (0..24).filter(|hour| *hour != 1 + slot / 60) {
        app.travel_to(
            app::models::today()?
                .tomorrow()?
                .at(i8::try_from(hour)?, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        CongressusMemberSync::dispatch_due().await?;
    }
    queue.assert_not_pushed::<CongressusMemberSync>();
    crate::congressus_sync::at_night_slot(&app, a)?;
    CongressusMemberSync::dispatch_due().await?;

    queue.assert_pushed_where::<CongressusMemberSync>(|job| {
        job.vereniging == a && job.queue() == "congressus" && job.delay() == (slot % 60).minutes()
    });

    Ok(())
}

// NOTE: #1054: a page view never calls Congressus; the page shows the statuses the last sync read.
#[laravel::test]
async fn the_page_shows_the_statuses_the_sync_read_without_calling_congressus(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = fake(&idp, &listed(Vec::new()));
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    let congressus = || {
        http.recorded()
            .iter()
            .filter(|(request, _)| request.url().contains("api.congressus.nl"))
            .count()
    };
    let before = congressus();
    let page = as_user(app.get("/settings/koppelingen/congressus"), a, &pen).await;
    let details = page.assert_inertia().prop("details").cloned().expect("the key");
    assert!(
        details["members"]["statuses"].is_null(),
        "nothing before the first sync"
    );
    assert_eq!(congressus(), before, "the page made no request");

    sync(a).await?;
    let read = congressus();
    let page = as_user(app.get("/settings/koppelingen/congressus"), a, &pen).await;
    let details = page.assert_inertia().prop("details").cloned().expect("the key");

    assert_eq!(congressus(), read, "the page made no request");
    let names: Vec<&str> = details["members"]["statuses"]
        .as_array()
        .expect("the statuses")
        .iter()
        .filter_map(|status| status["name"].as_str())
        .collect();
    assert_eq!(names, ["Lid", "Reünist", "Oud-lid"]);

    Ok(())
}

// NOTE: decision on #995 (owner, 2026-12-19): a recovery code gives a member whose access ended no
// new passkey and no session (ASVS 5.0 7.4.2).
#[laravel::test]
async fn a_recovery_does_not_pass_the_switch(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(31, "Anna", Some("anna@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let anna = synced(a, 31).await?.expect("Anna");
    let queue = queue::fake();
    a.scope(async || Invitation::from_console(&anna, Offer::Member, "test").await.map(drop))
        .await?;
    let link = sent_link(&app, &queue, "anna@example.test").await;
    let (enrolled, _) = crate::sign_in::enrolled(&app, &link).await;
    let codes = crate::sign_in::follow(&app, &enrolled)
        .await
        .assert_inertia()
        .prop("codes")
        .and_then(Value::as_array)
        .and_then(|codes| codes.first())
        .and_then(Value::as_str)
        .map(str::to_owned)
        .expect("a recovery code");

    as_user(app.put(MEMBERS).json(json!({ "sign_in": false })), a, &pen)
        .await
        .assert_redirect_to("/settings/koppelingen/congressus");

    let mail = mail::fake();
    let page = app.get("/recovery").await;
    let started = app
        .post("/recovery")
        .with_cookies_from(&page)
        .form([("email", "anna@example.test"), ("code", codes.as_str())])
        .await;
    started.assert_redirect_to("/recovery/code");
    let sent = mail.queued::<RecoveryCodeMail>();
    let code = sent.first().expect("the e-mailed code").mailable().code().to_owned();
    let passed = app
        .post("/recovery/code")
        .with_cookies_from(&started)
        .from("/recovery/code")
        .form([("code", code.as_str())])
        .await;
    passed.assert_redirect_to("/recovery/passkey");
    let prompt = crate::sign_in::follow(&app, &passed).await;
    let options = prompt.assert_inertia().prop("options").cloned().expect("options");
    let mut passkey = crate::sign_in::Authenticator::new();
    app.post("/recovery/passkey")
        .with_cookies_from(&prompt)
        .json(passkey.create(&options, UP | UV))
        .await
        .assert_status(422)
        .assert_guest();
    let held = a.scope(async || Passkey::of(&anna).await).await?;
    assert_eq!(held.len(), 1, "the recovery stored no passkey");

    Ok(())
}

// NOTE: decision on #995 (owner, 2026-12-20): removing the Congressus key ends the sessions of the
// members the list admitted without a role; a role holder keeps access (ASVS 5.0 7.4.2).
#[laravel::test]
async fn removing_the_key_ends_member_sessions_but_not_roles(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![
        member(31, "Anna", Some("anna@example.test"), 1),
        member(32, "Bram", Some("bram@example.test"), 1),
    ]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    connected(&app, a, &pen).await;
    sync(a).await?;
    let bram = synced(a, 32).await?.expect("Bram");
    a.scope(async || give_role(&pen, bram.id, Grant::Bestuur).await.map(drop))
        .await?;
    let anna = sign_in(&app, &idp, "31", "anna@example.test").await;
    anna.assert_redirect_to("/home");
    let bram = sign_in(&app, &idp, "32", "bram@example.test").await;
    bram.assert_redirect_to("/home");

    let _queue = queue::fake();
    as_user(app.delete("/integrations/congressus"), a, &pen)
        .await
        .assert_redirect();

    app.get("/home")
        .with_cookies_from(&anna)
        .await
        .assert_redirect_to("/sign-in");
    app.get("/home").with_cookies_from(&bram).await.assert_ok();
    as_user(app.get("/home"), a, &pen).await.assert_ok();

    Ok(())
}

// NOTE: #1261: a key saved before the issuer synced without admitting anyone, so connecting the
// Congressus issuer afterwards syncs at once instead of waiting for the night.
#[laravel::test]
async fn connecting_the_issuer_after_the_key_syncs_the_members_at_once(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let members = listed(vec![member(41, "Daan", Some("daan@example.test"), 1)]);
    let _http = fake(&idp, &members);
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _queue = queue::fake();
        as_user(
            app.post("/integrations/congressus").json(json!({ "key": KEY })),
            a,
            &pen,
        )
        .await
        .assert_redirect_to("/settings/koppelingen/congressus");
    }
    sync(a).await?;
    assert!(
        synced(a, 41).await?.is_none(),
        "without the issuer the sync admits nobody"
    );

    let queue = queue::fake();
    connect(&app, a, &pen).await;
    queue.assert_pushed::<CongressusMemberSync>();
    sync(a).await?;
    assert!(synced(a, 41).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn connecting_the_issuer_without_a_key_queues_no_sync(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let queue = queue::fake();

    connect(&app, a, &pen).await;

    assert!(queue.pushed::<CongressusMemberSync>().is_empty());

    Ok(())
}
