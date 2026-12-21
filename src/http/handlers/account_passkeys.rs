// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticated, Authorizable};
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use webauthn_rs::prelude::{
    PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential,
    RequestChallengeResponse, Webauthn,
};

use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::{account_handovers, issuer_sign_in};
use crate::http::middleware::SignedIn;
use crate::models::ONE_FACTOR;
use crate::models::{
    CHALLENGE_LIFETIME, Issuer, Locale, OpenItem, Passkey, PasskeyError, RolePolicy, SecondFactor, User, UserId,
    backed_up, device_bound, today,
};

const CEREMONY: &str = "account_passkeys";

/// The challenges of the passkeys page: one to sign in afresh, when the user holds a passkey, and
/// one to create a passkey.
#[derive(Serialize, Deserialize)]
struct Ceremony {
    confirm: Option<PasskeyAuthentication>,
    add: PasskeyRegistration,
    issued: Timestamp,
}

impl Ceremony {
    /// Takes the page's challenges from the session when they are still valid: each is used once.
    fn pull(session: &Session) -> Option<Self> {
        let ceremony = session.pull::<Self>(CEREMONY)?;

        (laravel::now().timestamp().duration_since(ceremony.issued) < CHALLENGE_LIFETIME).then_some(ceremony)
    }
}

/// A fresh passkey sign-in of the user, which allows one new passkey within [`CHALLENGE_LIFETIME`].
// NOTE: WebAuthn Level 3, 5.1.3: create() needs a click of its own; Safari spends the click on the
// sign-in before it (https://webkit.org/blog/11312/), so adding takes two.
#[derive(Serialize, Deserialize)]
pub(crate) struct Confirmed {
    user: UserId,
    at: Timestamp,
}

impl Confirmed {
    const KEY: &str = "account_passkey_confirmed";

    /// Records that `user` signed in afresh now.
    pub(crate) fn put(session: &Session, user: UserId) {
        session.put(
            Self::KEY,
            Self {
                user,
                at: laravel::now().timestamp(),
            },
        );
    }

    fn holds(confirmed: Option<Self>, user: UserId) -> bool {
        confirmed.is_some_and(|confirmed| {
            confirmed.user == user && laravel::now().timestamp().duration_since(confirmed.at) < CHALLENGE_LIFETIME
        })
    }
}

/// A new passkey with its name, and the fresh passkey sign-in that allows it; a user without a
/// passkey signed in again at the issuer instead.
#[derive(Deserialize)]
struct Addition {
    confirmation: Option<PublicKeyCredential>,
    credential: RegisterPublicKeyCredential,
    name: String,
}

/// The name a user gives a passkey.
#[laravel::input]
#[validate(authenticated)]
pub struct PasskeyName {
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: String,
}

/// Proposes the name of a new passkey from the platform the browser reports: the
/// `Sec-CH-UA-Platform` client hint, else the `User-Agent` header. The user may change it.
// NOTE: no specification governs this: our own design (decision on #266). The proposal is a
// default only; iPadOS Safari, for one, reports a Mac.
pub(crate) fn proposed_name(request: &Request) -> &'static str {
    let agent = request.header("user-agent").unwrap_or_default();
    match request
        .header("sec-ch-ua-platform")
        .map(|platform| platform.trim_matches('"'))
    {
        Some("macOS") => "Mac",
        Some("Windows") => "Windows",
        Some("Android") => "Android",
        Some("Chrome OS" | "Chromium OS") => "ChromeOS",
        Some("Linux") => "Linux",
        Some("iOS") if agent.contains("iPad") => "iPad",
        Some("iOS") => "iPhone",
        _ => platform(agent).unwrap_or("Passkey"),
    }
}

/// Names the platform a `User-Agent` header reports, if it names one.
pub(crate) fn platform(agent: &str) -> Option<&'static str> {
    [
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("CrOS", "ChromeOS"),
        ("Macintosh", "Mac"),
        ("Windows", "Windows"),
        ("Linux", "Linux"),
    ]
    .into_iter()
    .find_map(|(token, name)| agent.contains(token).then_some(name))
}

/// The fresh sign-in that allows removing a passkey or linking the issuer's account.
#[derive(Deserialize)]
struct Removal {
    confirmation: PublicKeyCredential,
}

/// Starts the fresh sign-in another page asks before it links the issuer's account, and returns its
/// challenge; none for a user without a passkey.
///
/// # Errors
///
/// Returns the database's error and a [`PasskeyError`] when a challenge cannot be made.
pub(crate) async fn start_confirmation(
    webauthn: &Webauthn,
    user: &User,
    session: &Session,
) -> laravel::Result<Option<RequestChallengeResponse>> {
    let held: Vec<_> = Passkey::of(user)
        .await?
        .into_iter()
        .map(|(_, credential)| credential)
        .collect();
    if held.is_empty() {
        return Ok(None);
    }
    let (options, confirm) = Passkey::start_confirming(webauthn, &held)?;
    let (_, add) = Passkey::start_adding(webauthn, user, &held).await?;
    session.put(
        CEREMONY,
        Ceremony {
            confirm: Some(confirm),
            add,
            issued: laravel::now().timestamp(),
        },
    );

    Ok(Some(options))
}

/// Shows the user's passkeys, with the challenges to sign in afresh and to create one more. A user
/// without a passkey who signs in through the issuer signs in again there instead; `issuer` says
/// whether that is still to do.
pub async fn index(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Page> {
    let (rows, held): (Vec<_>, Vec<_>) = Passkey::of(&user).await?.into_iter().unzip();
    let (confirm, confirm_state) = if held.is_empty() {
        (None, None)
    } else {
        let (options, state) = Passkey::start_confirming(&webauthn, &held)?;
        (Some(options), Some(state))
    };
    let issuer =
        if held.is_empty() && user.issuer_subject_index.is_some() && Issuer::of(user.vereniging_id).await?.is_some() {
            Some(json!({
                "reauthenticated": issuer_sign_in::holds_reauthentication(&session, user.id, CHALLENGE_LIFETIME),
                "handover": session.get::<bool>(account_handovers::ASKED).unwrap_or_default(),
            }))
        } else {
            None
        };
    let (add, add_state) = Passkey::start_adding(&webauthn, &user, &held).await?;
    session.put(
        CEREMONY,
        Ceremony {
            confirm: confirm_state,
            add: add_state,
            issued: laravel::now().timestamp(),
        },
    );
    let mut passkeys = Vec::with_capacity(rows.len());
    for (row, credential) in rows.iter().zip(&held) {
        passkeys.push(json!({
            "id": row.id,
            "name": row.label().await?,
            "created": row.created_at,
            "used": row.used_at,
            "backedUp": backed_up(credential),
            "deviceBound": device_bound(credential),
        }));
    }

    // NOTE: decision on #480 (2026-12-18): a passkey account links its issuer account from here.
    let issuer_link = match Issuer::of(user.vereniging_id).await? {
        Some(_) if user.issuer_subject_index.is_some() => Some("linked"),
        Some(_) if !held.is_empty() => Some("open"),
        _ => None,
    };

    // A one-factor role holder without a passkey lands here from a page of the role (#57).
    let role_needs_passkey = laravel::context::get_hidden::<UserId>(ONE_FACTOR) == Some(user.id)
        && SecondFactor::step(&user).await? == Some("/account/passkeys");

    let handover = user.can(RolePolicy::appoint, ()).await?;
    // NOTE: owner, 2026-12-21 (#1378): the outgoing person sees what is still open; nothing blocks.
    let open_work = if handover {
        OpenItem::of(&user, today()?, Locale::of(&request)).await?
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Account/Passkeys",
        props! {
            passkeys => passkeys,
            confirm => confirm,
            confirmed => Confirmed::holds(session.get(Confirmed::KEY), user.id),
            issuer => issuer,
            issuerLink => issuer_link,
            add => add,
            proposedName => proposed_name(&request),
            hardwareKeyDue => SignedIn::is_hardware_key_due(&session),
            roleNeedsPasskey => role_needs_passkey,
            handover => handover,
            openWork => open_work,
        },
    ))
}

/// Adds a passkey after a fresh sign-in with one the user holds, or, for a user without one, after
/// signing in again at the issuer (ASVS 5.0 7.5.1).
///
/// The body holds the answers as `PublicKeyCredential.toJSON()` gives them: `confirmation` to the
/// sign-in challenge, left out after a [`Confirmed`] sign-in or the issuer, and `credential` to the
/// creation challenge of the page.
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let (Some(body), Some(Ceremony { confirm, add, .. })) = (answer::<Addition>(&request), Ceremony::pull(&session))
    else {
        return refused(&user, &request_id);
    };
    let name = PasskeyName { name: body.name };
    name.validate().await?;
    match (&body.confirmation, confirm) {
        (Some(confirmation), Some(confirm)) => {
            if let Err(error) = Passkey::confirm(&webauthn, &user, confirmation, &confirm).await {
                return refusal(error, &user, &request_id);
            }
        }
        (None, Some(_)) if Confirmed::holds(session.pull(Confirmed::KEY), user.id) => {}
        // NOTE: decision on #299 (#475): the issuer's re-authentication counts only for a first passkey,
        // used once and within the page's challenge lifetime.
        (None, None)
            if issuer_sign_in::reauthenticated(&session, user.id, CHALLENGE_LIFETIME)
                && Passkey::of(&user).await?.is_empty() => {}
        _ => return refused(&user, &request_id),
    }
    session.regenerate()?;

    match Passkey::add(&webauthn, &user, &body.credential, &add, &name.name).await {
        Ok(_) => {
            // A refused passkey that can be backed up never gets here, so the one added counts.
            SignedIn::hardware_key_due(&session, false);
            inertia.flash("changed", true);
            Ok(redirect!(index))
        }
        // A redirect without errors commits the record of the refusal with the request.
        Err(error) if matches!(error.downcast_ref(), Some(PasskeyError::NotDeviceBound)) => {
            Passkey::record_synced_refusal(user.vereniging_id, user.id).await?;
            inertia.flash("hardwareKey", true);
            Ok(redirect!(index))
        }
        Err(error) if error.status() == 422 => laravel::validation::invalid!(credential => "passkey"),
        Err(error) => Err(error),
    }
}

/// Renames a passkey of the user; a name is a label, so it asks no fresh sign-in.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(passkey): Params<i64>,
    Valid(input): Valid<PasskeyName>,
) -> laravel::Result<Redirect> {
    Passkey::rename(&user, passkey, &input.name).await?;

    Ok(redirect!(index))
}

/// Removes a passkey of the user after a fresh sign-in, never the last one.
///
/// The body holds `confirmation`, the answer to the page's sign-in challenge.
pub async fn destroy(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    Params(passkey): Params<i64>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    confirmed(&webauthn, &user, &session, &request_id, &request).await?;

    match Passkey::remove(&user, passkey).await {
        Ok(()) => {
            inertia.flash("changed", true);
            Ok(redirect!(index))
        }
        Err(error) if matches!(error.downcast_ref(), Some(PasskeyError::Last)) => {
            laravel::validation::invalid!(credential => "lastPasskey")
        }
        Err(error) if error.status() == 422 => laravel::validation::invalid!(credential => "passkey"),
        Err(error) => Err(error),
    }
}

/// Checks the fresh passkey sign-in in the body's `confirmation` against the page's challenge,
/// which it uses up.
///
/// # Errors
///
/// Returns a validation error on `credential` for a missing, stale or wrong answer, and any other
/// error of the check.
pub(crate) async fn confirmed(
    webauthn: &Webauthn,
    user: &User,
    session: &Session,
    request_id: &RequestId,
    request: &Request,
) -> laravel::Result<()> {
    let (
        Some(body),
        Some(Ceremony {
            confirm: Some(confirm), ..
        }),
    ) = (answer::<Removal>(request), Ceremony::pull(session))
    else {
        return refused(user, request_id).map(drop);
    };
    if let Err(error) = Passkey::confirm(webauthn, user, &body.confirmation, &confirm).await {
        return refusal(error, user, request_id).map(drop);
    }

    session.regenerate()
}

/// Logs a refused fresh sign-in with ids only and answers it as a wrong passkey.
// NOTE: ASVS 5.0 16.3.1: a failed authentication is logged; the audit log would roll back with the
// refused request, so the record goes to the application log.
pub(crate) fn refused(user: &User, request_id: &RequestId) -> laravel::Result<Redirect> {
    tracing::info!(
        user = %user.id,
        vereniging = %user.vereniging_id,
        request = %request_id,
        "a fresh passkey sign-in was refused"
    );
    laravel::validation::invalid!(credential => "passkey");
}

/// Answers a failed fresh sign-in: a refusal is logged and shown as a wrong passkey, any other error
/// goes up.
pub(crate) fn refusal(error: laravel::Error, user: &User, request_id: &RequestId) -> laravel::Result<Redirect> {
    if error.status() == 422 {
        return refused(user, request_id);
    }

    Err(error)
}
