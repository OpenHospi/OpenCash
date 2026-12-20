// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reset of another user's passkeys: by the penningmeester at once, and for a penningmeester by
//! two bestuursleden, whose proposal expires or is withdrawn; the sessions end, the codes are void
//! and a new invitation keeps the role.

use std::cell::RefCell;

use app::mail::{InvitationMail, PasskeyNotice, SendInvitation};
use app::models::{
    AuditAction, AuditRecord, Grant, Invitation, Passkey, PasskeyChange, PasskeyReset, RoleKind, User, UserId,
    VerenigingId,
};
use laravel::db;
use laravel::mail;
use laravel::queue;
use laravel::testing::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::roles::{Cast, as_user};
use crate::sign_in::{Authenticator, UP, UV, app_url, enrolled};
use crate::verenigingen::{give_role, member};

const USERS: &str = "/settings/users";

fn reset_of(user: &User) -> String {
    format!("{USERS}/{}/passkey-reset", user.id)
}

/// Gives each user a first passkey, as the invitation does.
pub(crate) async fn with_passkeys(vereniging: VerenigingId, users: &[&User]) -> laravel::Result<()> {
    for user in users {
        with_passkey(vereniging, user).await?;
    }
    Ok(())
}

/// Gives `user` a first passkey and returns the authenticator that holds it.
pub(crate) async fn with_passkey(vereniging: VerenigingId, user: &User) -> laravel::Result<Authenticator> {
    let webauthn = laravel::resolve::<Webauthn>().await?;
    vereniging
        .scope(async || {
            let (options, state) = Passkey::start_enrolment(&webauthn, user).await?;
            let mut authenticator = Authenticator::new();
            let answer = authenticator.create(&serde_json::to_value(&options)?, UP | UV);
            let credential = Passkey::verify(&webauthn, &serde_json::from_value(answer)?, &state)?;
            Passkey::enrol(user, &credential, "Telefoon").await?;
            Ok(authenticator)
        })
        .await
}

/// What a reset leaves of a user: passkeys, unused recovery codes, whether the sessions ended,
/// and the role.
pub(crate) async fn state(
    vereniging: VerenigingId,
    user: &User,
) -> laravel::Result<(u64, i64, bool, Option<RoleKind>)> {
    vereniging
        .scope(async || {
            let passkeys = Passkey::query().filter(Passkey::user_id.eq(user.id)).count().await?;
            let codes = db::query!("SELECT count(*) FROM recovery_codes WHERE user_id = {user.id} AND used_at IS NULL")
                .scalar::<i64>()
                .await?
                .unwrap_or_default();
            let row = User::find_or_fail(user.id).await?;
            let role = row.role().await?.map(|role| role.kind);

            Ok((passkeys, codes, row.sessions_ended_at.is_some(), role))
        })
        .await
}

pub(crate) async fn audited(
    vereniging: VerenigingId,
    action: AuditAction,
) -> laravel::Result<Vec<(Option<UserId>, i64)>> {
    vereniging
        .scope(async || {
            Ok(AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .order_by(AuditRecord::id)
                .get()
                .await?
                .into_iter()
                .map(|record| (record.actor_id, record.subject_id))
                .collect())
        })
        .await
}

fn notified(queue: &queue::QueueFake, change: PasskeyChange) -> Vec<UserId> {
    let mut recipients: Vec<UserId> = queue
        .pushed::<PasskeyNotice>()
        .iter()
        .map(|pushed| pushed.job())
        .filter(|job| job.change == change)
        .map(|job| job.recipient)
        .collect();
    recipients.sort_by_key(|id| i64::from(*id));
    recipients
}

fn sorted(mut ids: Vec<UserId>) -> Vec<UserId> {
    ids.sort_by_key(|id| i64::from(*id));
    ids
}

// NOTE: ASVS 5.0 6.5.6, 7.4.1, 6.3.7 and the decision on #443: the penningmeester revokes another
// user's passkeys; the sessions end, the recovery codes are void, the user, the penningmeester and
// the bestuur are mailed and a new invitation follows.
#[laravel::test]
async fn the_penningmeester_resets_the_passkeys_of_a_bestuurslid(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    with_passkeys(cast.id, &[&cast.bestuurslid]).await?;
    assert_eq!(
        state(cast.id, &cast.bestuurslid).await?,
        (1, 10, false, Some(RoleKind::Bestuur))
    );
    let queue = queue::fake();

    as_user(app.post(reset_of(&cast.bestuurslid)), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);

    assert_eq!(
        state(cast.id, &cast.bestuurslid).await?,
        (0, 0, true, Some(RoleKind::Bestuur))
    );
    assert_eq!(
        notified(&queue, PasskeyChange::Reset),
        sorted(vec![cast.pen.id, cast.bestuurslid.id])
    );
    let resets = audited(cast.id, AuditAction::PasskeysReset).await?;
    assert_eq!(resets.len(), 1);
    assert_eq!(resets[0].0, Some(cast.pen.id));
    assert_eq!(audited(cast.id, AuditAction::PasskeyRemoved).await?.len(), 1);
    assert_eq!(
        audited(cast.id, AuditAction::SessionsEnded).await?,
        [(Some(cast.pen.id), cast.bestuurslid.id.into())]
    );
    let invitation = cast
        .id
        .scope(async || {
            Invitation::query()
                .filter(Invitation::user_id.eq(cast.bestuurslid.id))
                .order_by(Invitation::id.desc())
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(
        (invitation.sent_by, invitation.kind, invitation.accepted_at),
        (Some(cast.pen.id), None, None)
    );
    queue.assert_pushed_where::<SendInvitation>(|pushed| pushed.job().invitation == invitation.id);

    Ok(())
}

#[laravel::test]
async fn the_new_invitation_enrols_a_new_passkey_and_keeps_the_role(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    with_passkeys(cast.id, &[&cast.kascommissie]).await?;
    let queue = queue::fake();
    as_user(app.post(reset_of(&cast.kascommissie)), cast.id, &cast.pen)
        .await
        .assert_redirect_to(USERS);
    let pushed = queue.pushed::<SendInvitation>();
    let job = pushed.last().expect("an invitation").job();

    let mail = mail::fake();
    app.job(SendInvitation { ..*job }).await.assert_succeeded();
    let link = RefCell::new(String::new());
    mail.assert_sent_where::<InvitationMail>(|sent| {
        *link.borrow_mut() = sent.mailable().enrol().trim_start_matches(&app_url()).to_owned();
        sent.has_to("kascommissie@example.test")
    });
    let (response, _) = enrolled(&app, &link.into_inner()).await;

    response.assert_redirect_to("/recovery-codes").assert_authenticated();
    assert_eq!(
        state(cast.id, &cast.kascommissie).await?,
        (1, 10, true, Some(RoleKind::Kascommissie))
    );

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_resets_another_users_passkeys(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    with_passkeys(cast.id, &[&cast.bestuurslid, &cast.lid]).await?;

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        as_user(app.post(reset_of(&cast.lid)), cast.id, actor)
            .await
            .assert_forbidden();
    }
    as_user(app.post(reset_of(&cast.bestuurslid)), cast.id, &cast.lid)
        .await
        .assert_forbidden();
    assert_eq!(state(cast.id, &cast.lid).await?.0, 1);
    assert_eq!(state(cast.id, &cast.bestuurslid).await?.0, 1);
    assert!(audited(cast.id, AuditAction::PasskeysReset).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn nobody_resets_the_own_passkeys_or_a_user_without_one(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    with_passkeys(cast.id, &[&cast.pen]).await?;

    as_user(app.post(reset_of(&cast.pen)), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["role"]);
    as_user(app.post(reset_of(&cast.lid)), cast.id, &cast.pen)
        .await
        .assert_redirect_back_with_errors(&["role"]);
    assert_eq!(
        state(cast.id, &cast.pen).await?,
        (1, 10, false, Some(RoleKind::Penningmeester))
    );
    assert!(audited(cast.id, AuditAction::PasskeysReset).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_penningmeester_reaches_no_user_of_another_vereniging(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    with_passkeys(a.id, &[&a.bestuurslid]).await?;

    as_user(app.post(reset_of(&a.bestuurslid)), b.id, &b.pen)
        .await
        .assert_not_found();
    as_user(app.put(reset_of(&a.bestuurslid)), b.id, &b.pen)
        .await
        .assert_not_found();
    assert_eq!(state(a.id, &a.bestuurslid).await?.0, 1);

    Ok(())
}

// NOTE: decision on #443: the penningmeester's own reset is proposed by a bestuurslid and takes
// effect when a second bestuurslid confirms; both and the rest of the bestuur get a notice.
#[laravel::test]
async fn two_bestuursleden_reset_the_passkeys_of_the_penningmeester(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let second = second_bestuurslid(&cast).await?;
    with_passkeys(cast.id, &[&cast.pen]).await?;
    let reset = reset_of(&cast.pen);

    for actor in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(&reset), cast.id, actor).await.assert_forbidden();
        as_user(app.put(&reset), cast.id, actor).await.assert_forbidden();
    }
    as_user(app.put(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_not_found();

    let queue = queue::fake();
    as_user(app.post(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(
        state(cast.id, &cast.pen).await?,
        (1, 10, false, Some(RoleKind::Penningmeester))
    );
    assert_eq!(
        notified(&queue, PasskeyChange::ResetProposed),
        sorted(vec![cast.pen.id, cast.bestuurslid.id, second.id])
    );
    assert_eq!(audited(cast.id, AuditAction::PasskeyResetProposed).await?.len(), 1);
    as_user(app.get(USERS), cast.id, &second)
        .await
        .assert_inertia()
        .satisfies("people", |people: Vec<serde_json::Value>| {
            people.iter().any(|person| {
                person["id"] == serde_json::json!(cast.pen.id)
                    && person["resetProposedBy"] == serde_json::json!(cast.bestuurslid.id)
            })
        });

    // The proposer cannot confirm, and proposing again changes nothing.
    as_user(app.put(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_not_found();
    as_user(app.post(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(audited(cast.id, AuditAction::PasskeyResetProposed).await?.len(), 1);

    let queue = queue::fake();
    as_user(app.put(&reset), cast.id, &second)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(
        state(cast.id, &cast.pen).await?,
        (0, 0, true, Some(RoleKind::Penningmeester))
    );
    assert_eq!(
        notified(&queue, PasskeyChange::Reset),
        sorted(vec![cast.pen.id, cast.bestuurslid.id, second.id])
    );
    assert_eq!(
        audited(cast.id, AuditAction::PasskeysReset)
            .await?
            .first()
            .map(|record| record.0),
        Some(Some(second.id))
    );
    queue.assert_pushed::<SendInvitation>();

    Ok(())
}

/// Gives the vereniging of `cast` a second bestuurslid, who may confirm a proposal.
async fn second_bestuurslid(cast: &Cast) -> laravel::Result<User> {
    cast.id
        .scope(async || {
            let user = member("tweede").await?;
            give_role(&cast.pen, user.id, Grant::Bestuur).await?;
            Ok(user)
        })
        .await
}

async fn proposals(vereniging: VerenigingId) -> laravel::Result<Vec<PasskeyReset>> {
    vereniging
        .scope(async || PasskeyReset::query().order_by(PasskeyReset::id).get().await)
        .await
}

// NOTE: decision on #443 (2026-12-18): a proposal to reset the penningmeester's passkeys expires
// after 7 days; the confirmation a minute before still counts, one a minute after is refused.
#[laravel::test]
async fn a_proposal_expires_after_seven_days(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let second = second_bestuurslid(&cast).await?;
    with_passkeys(cast.id, &[&cast.pen]).await?;
    let reset = reset_of(&cast.pen);
    let _queue = queue::fake();
    app.freeze_second();
    as_user(app.post(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);

    app.travel((7 * 24 * 60 + 1).minutes());
    as_user(app.put(&reset), cast.id, &second)
        .await
        .assert_redirect_back_with_errors(&["role"]);
    as_user(app.delete(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_back_with_errors(&["role"]);
    assert_eq!(
        state(cast.id, &cast.pen).await?,
        (1, 10, false, Some(RoleKind::Penningmeester))
    );
    as_user(app.get(USERS), cast.id, &second)
        .await
        .assert_inertia()
        .satisfies("people", |people: Vec<serde_json::Value>| {
            people
                .iter()
                .all(|person| person["resetProposedBy"] == serde_json::Value::Null)
        });

    // A new proposal takes the place of the expired one, which is recorded as expired.
    as_user(app.post(&reset), cast.id, &second)
        .await
        .assert_redirect_to(USERS);
    let rows = proposals(cast.id).await?;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].expired_at, Some(rows[0].proposed_at.plus(7.days())));
    assert_eq!((rows[1].proposed_by, rows[1].expired_at), (second.id, None));
    assert_eq!(
        audited(cast.id, AuditAction::PasskeyResetExpired).await?,
        [(None, rows[0].id)]
    );
    assert_eq!(audited(cast.id, AuditAction::PasskeyResetProposed).await?.len(), 2);
    as_user(app.put(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(state(cast.id, &cast.pen).await?.0, 0);

    Ok(())
}

#[laravel::test]
async fn a_proposal_still_counts_on_its_seventh_day(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let second = second_bestuurslid(&cast).await?;
    with_passkeys(cast.id, &[&cast.pen]).await?;
    let reset = reset_of(&cast.pen);
    let _queue = queue::fake();
    app.freeze_second();
    as_user(app.post(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);

    app.travel((7 * 24 * 60 - 1).minutes());
    as_user(app.put(&reset), cast.id, &second)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(state(cast.id, &cast.pen).await?.0, 0);
    assert!(audited(cast.id, AuditAction::PasskeyResetExpired).await?.is_empty());

    Ok(())
}

// NOTE: decision on #443 (2026-12-18): the proposer withdraws an open proposal before a second
// bestuurslid confirms it; the withdrawal is audited.
#[laravel::test]
async fn the_proposer_withdraws_a_proposal(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let second = second_bestuurslid(&cast).await?;
    with_passkeys(cast.id, &[&cast.pen]).await?;
    let reset = reset_of(&cast.pen);
    let _queue = queue::fake();
    as_user(app.post(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);

    as_user(app.delete(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);

    let rows = proposals(cast.id).await?;
    assert!(rows[0].withdrawn_at.is_some());
    assert_eq!(
        audited(cast.id, AuditAction::PasskeyResetWithdrawn).await?,
        [(Some(cast.bestuurslid.id), rows[0].id)]
    );
    as_user(app.put(&reset), cast.id, &second).await.assert_not_found();
    as_user(app.delete(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_not_found();
    assert_eq!(
        state(cast.id, &cast.pen).await?,
        (1, 10, false, Some(RoleKind::Penningmeester))
    );

    // A withdrawn proposal leaves room for a new one.
    as_user(app.post(&reset), cast.id, &second)
        .await
        .assert_redirect_to(USERS);
    assert_eq!(proposals(cast.id).await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn only_the_proposer_withdraws_a_proposal(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let second = second_bestuurslid(&cast).await?;
    with_passkeys(cast.id, &[&cast.pen]).await?;
    let reset = reset_of(&cast.pen);
    let _queue = queue::fake();
    as_user(app.post(&reset), cast.id, &cast.bestuurslid)
        .await
        .assert_redirect_to(USERS);

    as_user(app.delete(&reset), cast.id, &second).await.assert_not_found();
    for actor in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.delete(&reset), cast.id, actor).await.assert_forbidden();
    }
    for actor in [&b.pen, &b.bestuurslid] {
        as_user(app.delete(&reset), b.id, actor).await.assert_not_found();
    }
    assert!(proposals(cast.id).await?[0].withdrawn_at.is_none());
    assert!(audited(cast.id, AuditAction::PasskeyResetWithdrawn).await?.is_empty());

    Ok(())
}

// NOTE: decision on #443 (2026-12-18) and #505: the hourly task marks each lapsed proposal of every
// vereniging expired at the moment it lapsed, writes its audit record once and leaves the rest open.
#[laravel::test]
async fn the_schedule_expires_lapsed_proposals_of_every_vereniging(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    with_passkeys(a.id, &[&a.pen]).await?;
    with_passkeys(b.id, &[&b.pen]).await?;
    let _queue = queue::fake();
    app.freeze_second();
    as_user(app.post(reset_of(&a.pen)), a.id, &a.bestuurslid)
        .await
        .assert_redirect_to(USERS);
    app.travel(2.days());
    as_user(app.post(reset_of(&b.pen)), b.id, &b.bestuurslid)
        .await
        .assert_redirect_to(USERS);

    app.travel((5 * 24 * 60 + 1).minutes());
    PasskeyReset::expire_lapsed().await?;
    let lapsed = proposals(a.id).await?;
    assert_eq!(lapsed[0].expired_at, Some(lapsed[0].proposed_at.plus(7.days())));
    assert_eq!(
        audited(a.id, AuditAction::PasskeyResetExpired).await?,
        [(None, lapsed[0].id)]
    );
    assert_eq!(proposals(b.id).await?[0].expired_at, None);
    assert!(audited(b.id, AuditAction::PasskeyResetExpired).await?.is_empty());

    app.travel(2.days());
    PasskeyReset::expire_lapsed().await?;
    PasskeyReset::expire_lapsed().await?;
    let later = proposals(b.id).await?;
    assert_eq!(later[0].expired_at, Some(later[0].proposed_at.plus(7.days())));
    assert_eq!(
        audited(b.id, AuditAction::PasskeyResetExpired).await?,
        [(None, later[0].id)]
    );
    assert_eq!(audited(a.id, AuditAction::PasskeyResetExpired).await?.len(), 1);
    assert_eq!(
        state(a.id, &a.pen).await?,
        (1, 10, false, Some(RoleKind::Penningmeester))
    );

    Ok(())
}

#[laravel::test]
async fn only_the_app_finds_the_verenigingen_with_open_proposals(_app: Application) -> laravel::Result<()> {
    let callers = db::query!(
        "SELECT r.rolname FROM pg_roles r
         WHERE r.rolname IN ('opencash', 'opencash_admin', 'opencash_rekey')
           AND has_function_privilege(r.oid, 'verenigingen_with_open_passkey_resets(timestamptz)', 'EXECUTE')"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(callers, ["opencash"]);

    Ok(())
}
