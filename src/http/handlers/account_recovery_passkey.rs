// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The new passkey of an account whose recovery passed both codes.

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::inertia::{self, Inertia, props};
use laravel::prelude::*;
use webauthn_rs::prelude::{RegisterPublicKeyCredential, Webauthn};

use crate::http::handlers::account_passkeys::{self, proposed_name};
use crate::http::handlers::account_recovery;
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::middleware::SignedIn;
use crate::models::{DEVICE_COOKIE, KnownDevice, Notice, Passkey, PasskeyError, Recovered, User, Vereniging};

pub(crate) const RECOVERED: &str = "account_recovered";

/// Shows the prompt for the new passkey, or the start of a recovery when none passed.
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Response> {
    let Some(mut recovered) = session.pull::<Recovered>(RECOVERED).filter(Recovered::holds) else {
        return Ok(redirect!(account_recovery::show).into_response());
    };
    let id = recovered.vereniging;
    let (vereniging, options) = id
        .scope(async || {
            let vereniging = Vereniging::find_or_fail(id).await?;
            let user = User::find_or_fail(recovered.user).await?;
            let held: Vec<_> = Passkey::of(&user)
                .await?
                .into_iter()
                .map(|(_, credential)| credential)
                .collect();
            let (options, state) = Passkey::start_adding(&webauthn, &user, &held).await?;
            recovered.registration = Some(state);
            Ok((vereniging, options))
        })
        .await?;
    session.put(RECOVERED, recovered);

    Ok(inertia::render(
        "Auth/RecoveryPasskey",
        props! { vereniging => vereniging.name, options => options },
    )
    .into_response())
}

/// Stores the new passkey, uses the recovery code and signs the user in under a new session id,
/// then offers to end the other sessions (ASVS 5.0 7.4.3).
///
/// The body is the authenticator's answer as `PublicKeyCredential.toJSON()` gives it.
pub async fn store(
    webauthn: Inject<Webauthn>,
    auth: Auth<User>,
    session: Session,
    inertia: Inertia,
    request: Request,
) -> laravel::Result<Redirect> {
    let recovered = session.pull::<Recovered>(RECOVERED).filter(Recovered::holds);
    let (Some(answer), Some(recovered)) = (answer::<RegisterPublicKeyCredential>(&request), recovered) else {
        laravel::validation::invalid!(credential => "recoveryOver");
    };
    let Some(state) = &recovered.registration else {
        laravel::validation::invalid!(credential => "recoveryOver");
    };
    let name = proposed_name(&request);
    let vereniging = recovered.vereniging;
    // NOTE: decision on #995 (owner, 2026-12-19): a member whose access ended gets no new passkey
    // either; ASVS 5.0 16.3.1: the refusal is logged with ids only.
    let admitted = vereniging
        .scope(async || User::find_or_fail(recovered.user).await?.admitted().await)
        .await?;
    if !admitted {
        tracing::info!(vereniging = %vereniging, user = %recovered.user, "a recovery of a member without access was refused");
        laravel::validation::invalid!(credential => "noAccess");
    }
    let user = vereniging
        .scope(async || Passkey::recover(&webauthn, &recovered, &answer, state, name).await)
        .await;

    match user {
        Ok(user) => {
            auth.login(&user).await?;
            SignedIn::start(&session, user.vereniging_id);
            inertia.flash("changed", true);
            let device = KnownDevice::signed_in(&user, request.cookie(DEVICE_COOKIE), Notice::Skip).await?;
            Ok(redirect!(account_passkeys::index).with_cookie(device))
        }
        Err(error) if matches!(error.downcast_ref(), Some(PasskeyError::NotDeviceBound)) => {
            Passkey::record_synced_refusal(vereniging, recovered.user).await?;
            session.put(RECOVERED, recovered);
            laravel::validation::invalid!(credential => "hardwareKey");
        }
        Err(error) if error.status() == 422 => {
            // The page makes a new challenge, so the user may try again while the recovery holds.
            session.put(RECOVERED, recovered);
            laravel::validation::invalid!(credential => "passkey");
        }
        Err(error) => Err(error),
    }
}
