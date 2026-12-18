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

use super::{Enrolment, SIGNUP, Step, email, reached};
use crate::config::signup::SignupLimits;
use crate::encryption;
use crate::http::handlers::account_passkeys::proposed_name;
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::recovery_codes::{self, RECOVERY_CODES};
use crate::http::middleware::SignedIn;
use crate::kvk::{Bedrijfsdata, KvkCheck, KvkProvider};
use crate::models::{Application, DEVICE_COOKIE, KnownDevice, Notice, Passkey, Signup, SignupSignIn, User, Vereniging};

/// Shows the passkey button, with a challenge for the ids taken for the vereniging and its
/// penningmeester.
pub async fn show(webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Response> {
    let mut applying = match reached(&session, Step::Passkey) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };
    let (vereniging, user) = match &applying.enrolment {
        Some(enrolment) => (enrolment.vereniging, enrolment.user),
        None => (Vereniging::next_id().await?, User::next_id().await?),
    };
    let (options, state) = Passkey::start_signup(&webauthn, vereniging, user, &applying.applicant)?;
    applying.enrolment = Some(Enrolment {
        vereniging,
        user,
        state,
    });
    session.put(SIGNUP, applying);

    Ok(inertia::render(
        "Auth/Signup",
        props! { step => Step::Passkey as u8, options => options },
    )
    .into_response())
}

/// Founds the pending vereniging with the verified passkey, signs the applicant in and shows the
/// recovery codes once. The signup limits count here, as the administration is made.
///
/// The body is the authenticator's answer as `PublicKeyCredential.toJSON()` gives it.
// NOTE: docs/ARCHITECTURE.md 4.3: every outcome of the KvK check, a claim included, shows the
// applicant the same page, so nobody learns who uses OpenCash (ASVS 5.0 6.3.8).
pub async fn store(
    webauthn: Inject<Webauthn>,
    limits: Section<SignupLimits>,
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let mut applying = match reached(&session, Step::Passkey) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };
    // A challenge answers once: a refused passkey asks the page for a new one.
    let enrolment = applying.enrolment.take();
    session.put(SIGNUP, &applying);
    let (Some(answer), Some(enrolment), Some(registration), Some(year)) = (
        answer::<RegisterPublicKeyCredential>(&request),
        enrolment,
        applying.vereniging.as_ref(),
        applying.year.as_ref(),
    ) else {
        invalid!(credential => "passkey");
    };
    let Ok(credential) = Passkey::verify(&webauthn, &answer, &enrolment.state) else {
        invalid!(credential => "passkey");
    };
    for (key, limit) in email::founding_limits(&request, &limits) {
        rate_limit::attempt(&key, limit).await??;
    }
    let kvk_check = match &registration.kvk_number {
        Some(number) => Bedrijfsdata.check(number).await,
        None => KvkCheck::None,
    };
    let id = enrolment.vereniging;
    encryption::create_key(id).await?;
    let application = Application {
        vereniging: id,
        user: enrolment.user,
        applicant: &applying.applicant,
        registration,
        kvk_check,
        sign_in: SignupSignIn::Passkey,
        boekjaar_start: year.start,
        role_address: &year.role_address,
    };
    let founded = id
        .scope(async || Signup::found(application, &credential, proposed_name(&request)).await)
        .await;
    // NOTE: deploy/hetzner/opencash-key-delete.hcl: the app's token deletes no key, so a founding
    // that fails leaves its empty Transit key, which holds no data.
    let (user, codes) = match founded {
        Ok(founded) => founded,
        Err(error) if laravel::db::is_unique_violation(&error) => invalid!(credential => "passkey"),
        Err(error) => return Err(error),
    };
    session.forget(SIGNUP);
    auth.login(&user).await?;
    SignedIn::start(&session, user.vereniging_id);
    session.put(RECOVERY_CODES, codes);
    let device = KnownDevice::signed_in(&user, request.cookie(DEVICE_COOKIE), Notice::Skip).await?;

    Ok(redirect!(recovery_codes::show).with_cookie(device).into_response())
}
