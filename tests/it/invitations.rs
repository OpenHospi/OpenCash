// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Inviting a member, a bestuurslid, the kascommissie and the aspirant-penningmeester by e-mail.

use std::cell::RefCell;

use app::models::{
    AuditAction, AuditRecord, Invitation, InvitationMail, Passkey, RoleKind, SendInvitation, User, Vereniging,
    VerenigingId, VerenigingStatus,
};
use laravel::mail;
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::roles::{Cast, as_user};
use crate::sign_in::{Authenticator, UP, UV, app_url, enrolled, invited};
use crate::verenigingen::{accepted, vereniging};

const USERS: &str = "/settings/users";

fn invitation(email: &str, kind: Option<&str>) -> Vec<(&'static str, String)> {
    let mut form = vec![("name", "Noor Nieuw".to_owned()), ("email", email.to_owned())];
    if let Some(kind) = kind {
        form.push(("kind", kind.to_owned()));
    }
    if kind == Some("kascommissie") {
        form.push(("appointed_on", "2026-10-01".to_owned()));
    }
    form
}

async fn user_by_email(vereniging: VerenigingId, email: &str) -> laravel::Result<Option<User>> {
    vereniging
        .scope(async || {
            let index = User::index_of_email(vereniging, email).await?;
            User::query().filter(User::email_index.eq(index)).first().await
        })
        .await
}

async fn set_status(vereniging: VerenigingId, status: VerenigingStatus) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut row = Vereniging::find_or_fail(vereniging).await?;
            update!(row { status }).await.map(drop)
        })
        .await
}

/// Runs the last queued invitation e-mail and returns the link it carries, without the origin.
async fn link(app: &Application, queue: &queue::QueueFake, email: &str) -> String {
    let pushed = queue.pushed::<SendInvitation>();
    let job = pushed.last().expect("an invitation").job();
    let payload = format!("{job:?}");
    assert!(!payload.contains(email) && !payload.contains("Noor"), "{payload}");
    let mail = mail::fake();
    app.job(SendInvitation { ..*job }).await.assert_succeeded();
    let link = RefCell::new(String::new());
    mail.assert_sent_where::<InvitationMail>(|sent| {
        *link.borrow_mut() = sent.mailable().enrol().trim_start_matches(&app_url()).to_owned();
        sent.has_to(email)
    });

    link.into_inner()
}

#[laravel::test]
async fn the_penningmeester_and_a_bestuurslid_invite_into_every_role_below_the_penningmeester(
    app: Application,
) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let kinds = [
        (None, None),
        (Some("bestuur"), Some(RoleKind::Bestuur)),
        (Some("kascommissie"), Some(RoleKind::Kascommissie)),
        (Some("aspirant_penningmeester"), Some(RoleKind::AspirantPenningmeester)),
    ];

    for (who, actor) in [("pen", &cast.pen), ("bestuur", &cast.bestuurslid)] {
        for (index, (kind, expected)) in kinds.iter().enumerate() {
            let queue = queue::fake();
            let email = format!("{who}-{index}@example.test");
            as_user(app.post(USERS).form(invitation(&email, *kind)), cast.id, actor)
                .await
                .assert_redirect_to(USERS);
            let user = user_by_email(cast.id, &email).await?.expect("the invited user");
            let before = cast.id.scope(async || user.role().await).await?;
            assert!(before.is_none(), "the role waits for the first passkey");

            let link = link(&app, &queue, &email).await;
            assert!(link.contains("invitation="));
            enrolled(&app, &link).await.0.assert_authenticated();
            let role = cast.id.scope(async || user.role().await).await?;
            assert_eq!(role.as_ref().map(|role| role.kind), *expected, "{who} {kind:?}");
            if *expected == Some(RoleKind::Kascommissie) {
                assert_eq!(
                    role.and_then(|role| role.appointed_on),
                    Some(laravel::time::civil::date(2026, 10, 1))
                );
            }
        }
    }

    Ok(())
}

#[laravel::test]
async fn each_invitation_writes_an_audit_record_by_the_actor(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    as_user(
        app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_to(USERS);

    cast.id
        .scope(async || {
            let sent = Invitation::query()
                .order_by(Invitation::id.desc())
                .first_or_fail()
                .await?;
            let record = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::InvitationSent))
                .filter(AuditRecord::subject_id.eq(i64::from(sent.id)))
                .first_or_fail()
                .await?;
            assert_eq!(record.actor_id, Some(cast.bestuurslid.id));
            assert_eq!(sent.sent_by, Some(cast.bestuurslid.id));

            Ok(())
        })
        .await
}

#[laravel::test]
async fn the_aspirant_the_kascommissie_and_a_member_cannot_invite(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();

    for actor in [&cast.aspirant, &cast.kascommissie, &cast.lid] {
        for kind in [
            None,
            Some("bestuur"),
            Some("kascommissie"),
            Some("aspirant_penningmeester"),
        ] {
            as_user(
                app.post(USERS).form(invitation("noor@example.test", kind)),
                cast.id,
                actor,
            )
            .await
            .assert_forbidden();
        }
    }
    app.post(USERS)
        .form(invitation("noor@example.test", None))
        .await
        .assert_redirect_to("/sign-in");
    assert!(queue.pushed::<SendInvitation>().is_empty());
    assert!(user_by_email(cast.id, "noor@example.test").await?.is_none());

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: appointing a penningmeester takes two bestuursleden, never an
// invitation.
#[laravel::test]
async fn nobody_invites_a_penningmeester(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    for actor in [&cast.pen, &cast.bestuurslid] {
        as_user(
            app.post(USERS)
                .form(invitation("noor@example.test", Some("penningmeester"))),
            cast.id,
            actor,
        )
        .await
        .assert_redirect_back_with_errors(&["kind"]);
    }
    assert!(user_by_email(cast.id, "noor@example.test").await?.is_none());

    Ok(())
}

// NOTE: BW 2:48 lid 2: the ALV appoints the kascommissie, which is no part of the bestuur.
#[laravel::test]
async fn a_kascommissie_invitation_needs_the_alv_date_and_refuses_a_bestuurslid(
    app: Application,
) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let mut undated = invitation("noor@example.test", Some("kascommissie"));
    undated.retain(|(key, _)| *key != "appointed_on");
    as_user(app.post(USERS).form(undated), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["appointed_on"]);
    let mut dated_member = invitation("noor@example.test", None);
    dated_member.push(("appointed_on", "2026-10-01".to_owned()));
    as_user(app.post(USERS).form(dated_member), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["appointed_on"]);

    for bestuurslid in ["pen@example.test", "bestuurslid@example.test"] {
        as_user(
            app.post(USERS).form(invitation(bestuurslid, Some("kascommissie"))),
            cast.id,
            &cast.pen,
        )
        .await
        .assert_redirect_back_with_errors(&["email"]);
    }
    let role = cast.id.scope(async || cast.bestuurslid.role().await).await?;
    assert_eq!(role.map(|role| role.kind), Some(RoleKind::Bestuur));

    Ok(())
}

#[laravel::test]
async fn an_address_with_a_role_is_taken_and_an_open_invitation_is_replaced(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();

    as_user(
        app.post(USERS)
            .form(invitation("aspirant@example.test", Some("bestuur"))),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_back_with_errors(&["email"]);
    for kind in [None, Some("bestuur")] {
        as_user(
            app.post(USERS).form(invitation("LID@example.test", kind)),
            cast.id,
            &cast.bestuurslid,
        )
        .await
        .assert_redirect_to(USERS);
    }
    assert_eq!(queue.pushed::<SendInvitation>().len(), 2);

    let first = link(&app, &queue, "lid@example.test").await;
    assert_eq!(
        cast.kind(&cast.lid).await?,
        None,
        "the role waits for the first passkey"
    );
    enrolled(&app, &first).await.0.assert_authenticated();
    assert_eq!(cast.kind(&cast.lid).await?, Some(RoleKind::Bestuur));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: a pending vereniging sends one invitation, for a second
// bestuurslid, and other e-mail waits for the OpenCash team.
#[laravel::test]
async fn a_pending_vereniging_invites_one_second_bestuurslid_and_nobody_else(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "A").await?;
    set_status(id, VerenigingStatus::Pending).await?;
    let queue = queue::fake();

    for kind in [None, Some("kascommissie"), Some("aspirant_penningmeester")] {
        as_user(app.post(USERS).form(invitation("noor@example.test", kind)), id, &pen)
            .await
            .assert_forbidden();
    }
    as_user(
        app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
        id,
        &pen,
    )
    .await
    .assert_redirect_to(USERS);
    as_user(
        app.post(USERS).form(invitation("tweede@example.test", Some("bestuur"))),
        id,
        &pen,
    )
    .await
    .assert_forbidden();
    // The same person may get the invitation again (owner, 2026-12-17, on #225).
    let noor = user_by_email(id, "noor@example.test").await?.expect("noor");
    as_user(app.post(format!("{USERS}/{}/invitation", noor.id)), id, &pen)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(queue.pushed::<SendInvitation>().len(), 2);

    as_user(app.get(USERS), id, &pen)
        .await
        .assert_inertia()
        .equals("invites", json!([]))
        .equals("people.1.resend", true);

    Ok(())
}

#[laravel::test]
async fn a_rejected_or_suspended_vereniging_invites_nobody(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    for status in [VerenigingStatus::Rejected, VerenigingStatus::Suspended] {
        set_status(cast.id, status).await?;
        as_user(
            app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
            cast.id,
            &cast.pen,
        )
        .await
        .assert_forbidden();
    }

    Ok(())
}

// NOTE: ASVS 5.0 6.4.1: an activation link works a short time and only once.
#[laravel::test]
async fn sending_again_voids_the_earlier_link(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();
    as_user(
        app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    let first = link(&app, &queue, "noor@example.test").await;
    let noor = user_by_email(cast.id, "noor@example.test").await?.expect("noor");

    as_user(
        app.post(format!("{USERS}/{}/invitation", noor.id)),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_to(USERS);
    let second = link(&app, &queue, "noor@example.test").await;
    assert_ne!(first, second);

    app.get(&first).await.assert_status(410);
    let (response, _) = enrolled(&app, &second).await;
    response.assert_authenticated();
    app.get(&second).await.assert_status(410);
    as_user(app.post(format!("{USERS}/{}/invitation", noor.id)), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["role"]);

    Ok(())
}

#[laravel::test]
async fn the_mail_of_a_voided_invitation_is_not_sent(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();
    as_user(
        app.post(USERS).form(invitation("noor@example.test", None)),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    let noor = user_by_email(cast.id, "noor@example.test").await?.expect("noor");
    as_user(app.post(format!("{USERS}/{}/invitation", noor.id)), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);

    let pushed = queue.pushed::<SendInvitation>();
    let mail = mail::fake();
    app.job(SendInvitation { ..*pushed[0].job() }).await.assert_succeeded();
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn who_may_resend_follows_who_may_invite(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();

    for actor in [&cast.aspirant, &cast.kascommissie, &cast.lid] {
        as_user(
            app.post(format!("{USERS}/{}/invitation", cast.bestuurslid.id)),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
    }
    as_user(
        app.post(format!("{USERS}/{}/invitation", cast.pen.id)),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_forbidden();
    // An accepted invitation has nothing left to send; an open one goes again.
    as_user(
        app.post(format!("{USERS}/{}/invitation", cast.kascommissie.id)),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_back_with_errors(&["role"]);
    as_user(
        app.post(USERS)
            .form(invitation("kim@example.test", Some("kascommissie"))),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    let kim = user_by_email(cast.id, "kim@example.test").await?.expect("kim");
    as_user(
        app.post(format!("{USERS}/{}/invitation", kim.id)),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_to(USERS);
    assert_eq!(queue.pushed::<SendInvitation>().len(), 2);

    Ok(())
}

#[laravel::test]
async fn a_bestuurslid_of_another_vereniging_reaches_no_user_here(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let queue = queue::fake();

    for actor in [&b.pen, &b.bestuurslid] {
        as_user(app.post(format!("{USERS}/{}/invitation", a.lid.id)), b.id, actor)
            .await
            .assert_not_found();
    }
    assert!(queue.pushed::<SendInvitation>().is_empty());
    as_user(
        app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
        b.id,
        &b.pen,
    )
    .await
    .assert_redirect_to(USERS);
    assert!(user_by_email(a.id, "noor@example.test").await?.is_none());
    assert!(user_by_email(b.id, "noor@example.test").await?.is_some());
    assert_eq!(a.kind(&a.lid).await?, None);

    Ok(())
}

#[laravel::test]
async fn the_page_offers_the_roles_each_user_may_invite_into(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let all = json!(["bestuur", "aspirant", "kascommissie", "declaratieIndiener"]);

    for actor in [&cast.pen, &cast.bestuurslid] {
        as_user(app.get(USERS), cast.id, actor)
            .await
            .assert_inertia()
            .equals("invites", all.clone())
            .equals("people.0.invited", false);
    }
    as_user(app.get(USERS), cast.id, &cast.aspirant)
        .await
        .assert_inertia()
        .equals("invites", json!([]));

    Ok(())
}

#[laravel::test]
async fn the_first_penningmeester_becomes_one_with_the_first_passkey(app: Application) -> laravel::Result<()> {
    let (id, link) = invited(&app, "Synthetica", "synthetica").await?;
    let pen = id.scope(async || User::query().first_or_fail().await).await?;
    assert!(id.scope(async || pen.role().await).await?.is_none());

    enrolled(&app, &link).await.0.assert_authenticated();
    let role = id.scope(async || pen.role().await).await?.expect("a role");
    assert_eq!((role.kind, role.may_book), (RoleKind::Penningmeester, true));

    Ok(())
}

fn tight_limits() -> Application {
    app::testing::configure()
        .with_envs([
            ("INVITATION_LIMIT_PER_USER", "3"),
            ("INVITATION_LIMIT_PER_VERENIGING", "4"),
        ])
        .create()
}

// NOTE: ASVS 5.0 2.4.1: anti-automation on sending e-mail, per user and per vereniging.
#[laravel::test(app = tight_limits)]
async fn invitations_are_limited_per_user_and_per_vereniging(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "A").await?;
    let queue = queue::fake();
    let send = async |actor: &User, email: &str| {
        as_user(app.post(USERS).form(invitation(email, Some("bestuur"))), id, actor).await
    };

    for email in ["b@example.test", "x1@example.test", "x2@example.test"] {
        send(&pen, email).await.assert_redirect_to(USERS);
    }
    // Past the limit a new address, an invited one and a role holder's get the same refusal.
    for email in ["x3@example.test", "x1@example.test", "pen@example.test"] {
        send(&pen, email)
            .await
            .assert_redirect_back()
            .assert_invalid_messages(&[("email", "tooManyInvitations")]);
    }
    let x1 = user_by_email(id, "x1@example.test").await?.expect("x1");
    as_user(app.post(format!("{USERS}/{}/invitation", x1.id)), id, &pen)
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("role", "tooManyInvitations")]);

    // Another bestuurslid has a count of their own, under the vereniging's.
    let b = user_by_email(id, "b@example.test").await?.expect("b");
    id.scope(async || accepted(b.id).await).await?;
    send(&b, "y1@example.test").await.assert_redirect_to(USERS);
    send(&b, "y2@example.test")
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("email", "tooManyInvitations")]);
    assert_eq!(queue.pushed::<SendInvitation>().len(), 4);
    assert!(user_by_email(id, "x3@example.test").await?.is_none());

    Ok(())
}

/// Opens an invitation link of an account with a passkey and answers its sign-in with `passkey`.
async fn accepted_with(app: &Application, link: &str, passkey: &mut Authenticator) -> TestResponse {
    let page = app.get(link).await;
    let props = page.assert_inertia().component("Auth/Passkey").page().props.clone();
    let action = props["action"]
        .as_str()
        .expect("an action")
        .trim_start_matches(&app_url())
        .to_owned();
    assert_eq!(action, link, "the answer goes back to the signed link");
    passkey.counter += 1;

    app.post(&action)
        .with_cookies_from(&page)
        .json(passkey.get(&props["options"], UP | UV))
        .await
}

/// A vereniging with a member without a role who signed up with a passkey, and that passkey.
async fn signed_up_member(app: &Application, cast: &Cast, email: &str) -> laravel::Result<(User, Authenticator)> {
    let queue = queue::fake();
    as_user(app.post(USERS).form(invitation(email, None)), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);
    let (response, passkey) = enrolled(app, &link(app, &queue, email).await).await;
    response.assert_authenticated();
    let member = user_by_email(cast.id, email).await?.expect("the member");
    assert!(cast.id.scope(async || member.role().await).await?.is_none());

    Ok((member, passkey))
}

// NOTE: the decision on #354: an account with a passkey accepts a role through the signed link
// with a fresh sign-in of that passkey.
#[laravel::test]
async fn a_member_with_a_passkey_accepts_a_role_by_signing_in_afresh(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (noor, mut passkey) = signed_up_member(&app, &cast, "noor@example.test").await?;
    let queue = queue::fake();
    as_user(
        app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
        cast.id,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect_to(USERS);
    let link = link(&app, &queue, "noor@example.test").await;

    accepted_with(&app, &link, &mut passkey)
        .await
        .assert_redirect_to("/home")
        .assert_authenticated_as(&noor);
    let role = cast.id.scope(async || noor.role().await).await?.expect("a role");
    assert_eq!(role.kind, RoleKind::Bestuur);
    cast.id
        .scope(async || {
            let record = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::RoleGranted))
                .filter(AuditRecord::subject_id.eq(role.id))
                .first_or_fail()
                .await?;
            assert_eq!(record.actor_id, Some(cast.bestuurslid.id));

            Ok(())
        })
        .await?;

    // The link is used: it opens nothing again, and a second answer finds no sign-in to finish.
    app.get(&link).await.assert_status(410);
    app.post(&link).json(json!({})).await.assert_status(422).assert_guest();

    Ok(())
}

#[laravel::test]
async fn another_account_an_expired_or_a_voided_link_accepts_nothing(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (noor, mut noors) = signed_up_member(&app, &cast, "noor@example.test").await?;
    let (_, mut stranger) = signed_up_member(&app, &cast, "sam@example.test").await?;
    let queue = queue::fake();
    let invite = async || {
        as_user(
            app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
            cast.id,
            &cast.pen,
        )
        .await
        .assert_redirect_to(USERS);
    };
    invite().await;
    let first = link(&app, &queue, "noor@example.test").await;

    // Another account's passkey gets the refusal of a wrong passkey, and nobody is signed in.
    accepted_with(&app, &first, &mut stranger)
        .await
        .assert_status(422)
        .assert_guest();
    // An expired link is refused by its signature.
    app.travel(25.hours());
    app.get(&first).await.assert_forbidden();
    app.travel_back();
    // A later invitation voids the link.
    invite().await;
    let second = link(&app, &queue, "noor@example.test").await;
    app.get(&first).await.assert_status(410);
    let altered = second.replace("signature=", "signature=0");
    app.post(&altered).json(json!({})).await.assert_forbidden();

    assert!(cast.id.scope(async || noor.role().await).await?.is_none());
    accepted_with(&app, &second, &mut noors)
        .await
        .assert_authenticated_as(&noor);

    Ok(())
}

// NOTE: WebAuthn Level 3, 5.1.10.2: as at sign-in, a credential id the server does not hold is
// told to the browser, which signals it with signalUnknownCredential.
#[laravel::test]
async fn an_unknown_passkey_on_an_invitation_is_refused_as_unknown(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (noor, mut passkey) = signed_up_member(&app, &cast, "noor@example.test").await?;
    let queue = queue::fake();
    as_user(
        app.post(USERS).form(invitation("noor@example.test", Some("bestuur"))),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect_to(USERS);
    let link = link(&app, &queue, "noor@example.test").await;

    let page = app.get(&link).await;
    let options = page.assert_inertia().component("Auth/Passkey").page().props["options"].clone();
    cast.id
        .scope(async || Passkey::query().filter(Passkey::user_id.eq(noor.id)).delete().await)
        .await?;
    passkey.counter += 1;
    app.post(&link)
        .with_cookies_from(&page)
        .json(passkey.get(&options, UP | UV))
        .await
        .assert_invalid_messages(&[("credential", "passkeyUnknown")])
        .assert_guest();
    assert!(cast.id.scope(async || noor.role().await).await?.is_none());

    Ok(())
}
