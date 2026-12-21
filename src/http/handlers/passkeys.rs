// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::prelude::*;
use webauthn_rs::prelude::{RegisterPublicKeyCredential, Webauthn};

use crate::http::handlers::account_passkeys::proposed_name;
use crate::http::handlers::invitations::{ENROLMENT, Enrolment};
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::handlers::recovery_codes::{self, RECOVERY_CODES};
use crate::http::handlers::sign_in_verenigingen;
use crate::http::middleware::SignedIn;
use crate::models::{DEVICE_COOKIE, Invitation, KnownDevice, Notice, Passkey, PasskeyError, User};

/// Stores the first passkey of an invited user under the name proposed from the device, which
/// accepts the invitation and its role, signs the user in and shows the recovery codes.
///
/// The body is the authenticator's answer as `PublicKeyCredential.toJSON()` gives it.
pub async fn store(
    webauthn: Inject<Webauthn>,
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let enrolment = session.pull::<Enrolment>(ENROLMENT);
    let (Some(answer), Some(enrolment)) = (answer::<RegisterPublicKeyCredential>(&request), enrolment) else {
        laravel::validation::invalid!(credential => "passkey");
    };
    let state = enrolment.state.fresh()?;
    let enrolled = enrolment
        .vereniging
        .scope(async || {
            let invitation = Invitation::open(enrolment.user, enrolment.invitation).await?;
            let user = User::find_or_fail(enrolment.user).await?;
            let credential = Passkey::verify(&webauthn, &answer, &state)?;
            let codes = Passkey::enrol(&user, &credential, proposed_name(&request)).await?;
            invitation.accept().await?;

            Ok((user, codes))
        })
        .await;

    match enrolled {
        Ok((user, codes)) => {
            auth.login(&user).await?;
            SignedIn::start(&session, user.vereniging_id);
            session.put(RECOVERY_CODES, codes);
            let device = KnownDevice::signed_in(&user, request.cookie(DEVICE_COOKIE), Notice::Skip).await?;

            Ok(redirect!(recovery_codes::show)
                .with_cookie(device)
                .with_cookie(sign_in_verenigingen::remember(user.vereniging_id)))
        }
        Err(error) if matches!(error.downcast_ref(), Some(PasskeyError::NotDeviceBound)) => {
            Passkey::record_synced_refusal(enrolment.vereniging, enrolment.user).await?;
            laravel::validation::invalid!(credential => "hardwareKey");
        }
        Err(error) if error.status() == 422 => laravel::validation::invalid!(credential => "passkey"),
        Err(error) => Err(error),
    }
}
