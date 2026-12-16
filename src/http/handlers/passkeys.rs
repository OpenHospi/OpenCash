// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::Auth;
use laravel::container::Inject;
use laravel::prelude::*;
use webauthn_rs::prelude::{RegisterPublicKeyCredential, Webauthn};

use crate::http::handlers::invitations::{ENROLMENT, Enrolment};
use crate::http::handlers::recovery_codes::{self, RECOVERY_CODES};
use crate::http::middleware::SignedIn;
use crate::models::{Passkey, PasskeyError, User};

/// Stores the first passkey of an invited user, signs the user in and shows the recovery codes.
///
/// The body is the authenticator's answer as `PublicKeyCredential.toJSON()` gives it.
pub async fn store(
    webauthn: Inject<Webauthn>,
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let answer: RegisterPublicKeyCredential =
        serde_json::from_value(request.json::<serde_json::Value>()?).map_err(|_| PasskeyError::Refused)?;
    let Some(enrolment) = session.pull::<Enrolment>(ENROLMENT) else {
        laravel::validation::invalid!(credential => "passkey");
    };
    let enrolled = enrolment
        .vereniging
        .scope(async || {
            let user = User::find(enrolment.user).await?.or_abort(404)?;
            let codes = Passkey::enrol(&webauthn, &user, &answer, &enrolment.state).await?;

            Ok((user, codes))
        })
        .await;

    match enrolled {
        Ok((user, codes)) => {
            auth.login(&user).await?;
            SignedIn::start(&session, user.vereniging_id);
            session.put(RECOVERY_CODES, codes);

            Ok(redirect!(recovery_codes::show))
        }
        Err(error) if error.status() == 422 => laravel::validation::invalid!(credential => "passkey"),
        Err(error) => Err(error),
    }
}
