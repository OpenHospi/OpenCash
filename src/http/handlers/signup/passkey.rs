// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The applicant's first passkey, which founds the pending administration and signs the applicant
//! in as its penningmeester.

use laravel::auth::Auth;
use laravel::config::Section;
use laravel::container::Inject;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::rate_limit;
use laravel::validation::invalid;
use webauthn_rs::prelude::{RegisterPublicKeyCredential, Webauthn};

use super::{Enrolment, Page, SIGNUP, founding_limits, in_use, reached, redirect_to};
use crate::config::signup::SignupLimits;
use crate::encryption;
use crate::http::handlers::account_passkeys::proposed_name;
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::recovery_codes::{self, RECOVERY_CODES};
use crate::http::middleware::SignedIn;
use crate::mail::{AgreementMailing, TeamSignupNotice};
use crate::models::agreement;
use crate::models::{
    Application, Challenge, DEVICE_COOKIE, KnownDevice, Notice, Passkey, Signup, SignupSignIn, User, Vereniging,
};

/// Shows the passkey button, with a challenge for the ids taken for the vereniging and its
/// penningmeester.
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Response> {
    let mut applying = match reached(&session, Page::Passkey) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };
    let Some(account) = &applying.account else {
        return Ok(redirect_to(Page::Account).into_response());
    };
    let (vereniging, user) = match &applying.enrolment {
        Some(enrolment) => (enrolment.vereniging, enrolment.user),
        None => (Vereniging::next_id().await?, User::next_id().await?),
    };
    let (options, state) = Passkey::start_signup(&webauthn, vereniging, user, &account.applicant)?;
    applying.enrolment = Some(Enrolment {
        vereniging,
        user,
        state: Challenge::new(state),
    });
    session.put(SIGNUP, applying);

    Ok(inertia::render(
        "Auth/Signup",
        props! { page => "passkey", step => Page::Passkey.step(), options => options },
    )
    .into_response())
}

/// Founds the pending vereniging with the verified passkey, signs the applicant in and shows the
/// recovery codes once. The signup limits count here, as the administration is made.
///
/// The body is the authenticator's answer as `PublicKeyCredential.toJSON()` gives it. A KvK number
/// that another administration took in the meantime goes to the page that says so.
pub async fn store(
    webauthn: Inject<Webauthn>,
    limits: Section<SignupLimits>,
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let mut applying = match reached(&session, Page::Passkey) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };
    // A challenge answers once: a refused passkey asks the page for a new one.
    let enrolment = applying.enrolment.take();
    session.put(SIGNUP, &applying);
    let (Some(answer), Some(enrolment), Some(registration), Some(account)) = (
        answer::<RegisterPublicKeyCredential>(&request),
        enrolment,
        applying.vereniging.as_ref(),
        applying.account.as_ref(),
    ) else {
        invalid!(credential => "passkey");
    };
    let Ok(credential) = Passkey::verify(&webauthn, &answer, &enrolment.state.fresh()?) else {
        invalid!(credential => "passkey");
    };
    for (key, limit) in founding_limits(&request, &limits) {
        rate_limit::attempt(&key, limit).await??;
    }
    let id = enrolment.vereniging;
    encryption::create_key(id).await?;
    let application = Application {
        vereniging: id,
        user: enrolment.user,
        applicant: &account.applicant,
        board_role: account.board_role,
        registration,
        sign_in: SignupSignIn::Passkey,
    };
    let founded = id
        .scope(async || Signup::found(application, &credential, proposed_name(&request)).await)
        .await;
    // NOTE: decision on #760 (2026-12-19): no handler deletes a key, so a founding that fails leaves
    // its empty Transit key, which holds no data.
    let (user, codes) = match founded {
        Ok(founded) => founded,
        Err(error) if laravel::db::is_unique_violation(&error) => {
            let taken = match &registration.kvk_number {
                Some(number) => Signup::kvk_number_in_use(number).await?,
                None => false,
            };
            if !taken {
                invalid!(credential => "passkey");
            }
            session.forget(SIGNUP);
            return Ok(redirect!(in_use::show).into_response());
        }
        Err(error) => return Err(error),
    };
    // NOTE: #722 (owner, 2026-12-18): the administration stands, so a notice the queue refuses is
    // reported and never fails the signup.
    if let Err(error) = TeamSignupNotice::queue(id).await {
        laravel::report(error);
    }
    if agreement::required()
        && let Err(error) = (AgreementMailing {
            vereniging: id,
            user: user.id,
        })
        .dispatch()
        .await
    {
        laravel::report(error);
    }
    session.forget(SIGNUP);
    auth.login(&user).await?;
    SignedIn::start(&session, user.vereniging_id);
    session.put(RECOVERY_CODES, codes);
    let device = KnownDevice::signed_in(&user, request.cookie(DEVICE_COOKIE), Notice::Skip).await?;

    Ok(redirect!(recovery_codes::show).with_cookie(device).into_response())
}
