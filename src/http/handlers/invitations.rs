// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{DiscoverableAuthentication, PasskeyRegistration, PublicKeyCredential, Webauthn};

use crate::http::handlers::home;
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::middleware::SignedIn;
use crate::models::{
    DEVICE_COOKIE, Invitation, InvitationId, KnownDevice, Notice, Passkey, PasskeyError, User, UserId, Vereniging,
    VerenigingId,
};

pub(crate) const ENROLMENT: &str = "enrolment";
const ACCEPTANCE: &str = "invitation_acceptance";

/// An enrolment that waits for the authenticator.
#[derive(Serialize, Deserialize)]
pub(crate) struct Enrolment {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub invitation: InvitationId,
    pub state: PasskeyRegistration,
}

/// The invitation a link carries, covered by its signature.
#[laravel::query]
pub struct Link {
    invitation: InvitationId,
}

/// A sign-in that accepts an invitation and waits for the authenticator.
#[derive(Serialize, Deserialize)]
pub(crate) struct Acceptance {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub invitation: InvitationId,
    pub state: DiscoverableAuthentication,
}

/// Opens the invitation link. A user without a passkey enrols the first one; a user with one
/// signs in with it afresh. Either accepts the invitation.
///
/// The route checks the signature and its expiry; a link that a later invitation voided or that a
/// passkey accepted gets a `410`.
pub async fn show(
    Params((vereniging, user)): Params<(VerenigingId, UserId)>,
    Query(link): Query<Link>,
    webauthn: Inject<Webauthn>,
    session: Session,
    request: Request,
) -> laravel::Result<Page> {
    let page = vereniging
        .scope(async || {
            let vereniging = Vereniging::find_or_fail(vereniging).await?;
            let invitation = Invitation::open(user, link.invitation).await?;
            let user = User::find_or_fail(user).await?;
            if Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await? {
                let (options, state) = Passkey::start_sign_in(&webauthn)?;
                session.put(
                    ACCEPTANCE,
                    Acceptance {
                        vereniging: vereniging.id,
                        user: user.id,
                        invitation: invitation.id,
                        state,
                    },
                );
                return Ok(inertia::render(
                    "Auth/Passkey",
                    props! {
                        vereniging => &vereniging.name,
                        options => options,
                        action => request.full_url(),
                    },
                ));
            }
            let (options, state) = Passkey::start_enrolment(&webauthn, &user).await?;
            session.put(
                ENROLMENT,
                Enrolment {
                    vereniging: vereniging.id,
                    user: user.id,
                    invitation: invitation.id,
                    state,
                },
            );

            Ok(inertia::render(
                "Auth/Enrol",
                props! {
                    vereniging => &vereniging.name,
                    options => options,
                },
            ))
        })
        .await?;

    Ok(page)
}

/// Accepts the invitation with a fresh sign-in of the invited user's own passkey, which gives the
/// role it offers, and signs the user in.
///
/// The body is the authenticator's answer as `PublicKeyCredential.toJSON()` gives it. A passkey of
/// another account gets the refusal of a wrong passkey, one the server does not hold the refusal of
/// an unknown passkey.
// NOTE: ASVS 5.0 6.4.1 and the decision on #354: the link is used once and never signs anyone in
// by itself; only the invited account's passkey accepts it.
pub async fn update(
    webauthn: Inject<Webauthn>,
    auth: Auth<User>,
    session: Session,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let acceptance = session.pull::<Acceptance>(ACCEPTANCE);
    let (Some(answer), Some(acceptance)) = (answer::<PublicKeyCredential>(&request), acceptance) else {
        invalid!(credential => "passkey");
    };
    let vereniging = acceptance.vereniging;
    let signed_in = Passkey::sign_in(&webauthn, &answer, acceptance.state, Some(vereniging)).await;
    let (user, due) = match signed_in {
        Ok((user, due)) if user.id == acceptance.user => (user, due),
        Ok(_) => return refused(request_id, vereniging, false),
        Err(error) if matches!(error.downcast_ref(), Some(PasskeyError::NotDeviceBound)) => {
            invalid!(credential => "hardwareKey")
        }
        Err(error) if error.status() == 422 => {
            let unknown = matches!(error.downcast_ref(), Some(PasskeyError::Unknown));
            return refused(request_id, vereniging, unknown);
        }
        Err(error) => return Err(error),
    };
    vereniging
        .scope(async || Invitation::open(user.id, acceptance.invitation).await?.accept().await)
        .await?;
    auth.login(&user).await?;
    SignedIn::start(&session, user.vereniging_id);
    SignedIn::hardware_key_due(&session, due);
    let device = KnownDevice::signed_in(&user, request.cookie(DEVICE_COOKIE), Notice::Send).await?;

    Ok(redirect!(home::show).with_cookie(device))
}

fn refused(request_id: RequestId, vereniging: VerenigingId, unknown: bool) -> laravel::Result<Redirect> {
    // NOTE: ASVS 5.0 16.3.1: a failed sign-in is logged, with ids only.
    tracing::info!(request = %request_id, vereniging = %vereniging, "an invitation sign-in was refused");
    // NOTE: WebAuthn Level 3, 5.1.10.2: the browser hears of an unknown credential id, so it can
    // call signalUnknownCredential and the authenticator stops offering it.
    if unknown {
        invalid!(credential => "passkeyUnknown");
    }
    invalid!(credential => "passkey");
}
