// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{DiscoverableAuthentication, PasskeyRegistration, PublicKeyCredential, Webauthn};

use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::{home, invitation_issuer, sign_in_verenigingen};
use crate::http::middleware::SignedIn;
use crate::models::{
    Challenge, DEVICE_COOKIE, Invitation, InvitationId, Issuer, IssuerKind, KnownDevice, Notice, Passkey, PasskeyError,
    User, UserId, Vereniging, VerenigingId,
};

pub(crate) const ENROLMENT: &str = "enrolment";
const ACCEPTANCE: &str = "invitation_acceptance";

/// An enrolment that waits for the authenticator.
#[derive(Serialize, Deserialize)]
pub(crate) struct Enrolment {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub invitation: InvitationId,
    pub state: Challenge<PasskeyRegistration>,
}

/// The vereniging and the invitation a link carries, covered by its signature.
#[laravel::query]
pub struct Link {
    pub(crate) vereniging: VerenigingId,
    pub(crate) invitation: InvitationId,
}

/// How long the invitation page's button to the issuer works.
const ISSUER_BUTTON_LIFETIME: i64 = 30;

/// The button that accepts an invitation through the vereniging's issuer.
#[derive(Serialize)]
struct IssuerButton {
    kind: IssuerKind,
    action: String,
}

/// A sign-in that accepts an invitation and waits for the authenticator.
#[derive(Serialize, Deserialize)]
pub(crate) struct Acceptance {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub invitation: InvitationId,
    pub state: Challenge<DiscoverableAuthentication>,
}

/// Opens the invitation link. A user without a passkey enrols the first one; a user with one
/// signs in with it afresh. Where the vereniging has an issuer, its account may accept the
/// invitation instead. Each accepts the invitation.
///
/// The route checks the signature and its expiry; a link that a later invitation voided or that a
/// passkey accepted gets a `410`.
pub async fn show(
    Params(user): Params<UserId>,
    Query(link): Query<Link>,
    webauthn: Inject<Webauthn>,
    session: Session,
    request: Request,
) -> laravel::Result<Page> {
    let page = link
        .vereniging
        .scope(async || {
            let vereniging = Vereniging::find_or_fail(link.vereniging).await?;
            let invitation = Invitation::open(user, link.invitation).await?;
            let user = User::find_or_fail(user).await?;
            let issuer = match Issuer::of(vereniging.id).await? {
                Some(issuer) => Some(IssuerButton {
                    kind: issuer.kind,
                    action: url::temporary_signed_route(
                        invitation_issuer::store,
                        ISSUER_BUTTON_LIFETIME.minutes(),
                        [
                            ("user", user.id.to_string()),
                            ("vereniging", vereniging.id.to_string()),
                            ("invitation", invitation.id.to_string()),
                        ],
                    )?,
                }),
                None => None,
            };
            if Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await? {
                let (options, state) = Passkey::start_sign_in(&webauthn)?;
                session.put(
                    ACCEPTANCE,
                    Acceptance {
                        vereniging: vereniging.id,
                        user: user.id,
                        invitation: invitation.id,
                        state: Challenge::new(state),
                    },
                );
                return Ok(inertia::render(
                    "Auth/Passkey",
                    props! {
                        vereniging => &vereniging.name,
                        options => options,
                        action => request.full_url(),
                        issuer => &issuer,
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
                    state: Challenge::new(state),
                },
            );

            Ok(inertia::render(
                "Auth/Enrol",
                props! {
                    vereniging => &vereniging.name,
                    options => options,
                    issuer => &issuer,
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
    let signed_in = Passkey::sign_in(&webauthn, &answer, acceptance.state.fresh()?, Some(vereniging)).await;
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

    Ok(redirect!(home::show)
        .with_cookie(device)
        .with_cookie(sign_in_verenigingen::remember(user.vereniging_id)))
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
