// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use webauthn_rs::prelude::{
    PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential, Webauthn,
};

use crate::http::handlers::home;
use crate::http::handlers::passkey_sign_in::answer;
use crate::models::{Passkey, PasskeyError, User, backed_up};

const CEREMONY: &str = "account_passkeys";

/// The challenges of the passkeys page: one to sign in afresh, one to create a passkey.
#[derive(Serialize, Deserialize)]
struct Ceremony {
    confirm: PasskeyAuthentication,
    add: PasskeyRegistration,
}

/// A new passkey, with the fresh sign-in that allows it.
#[derive(Deserialize)]
struct Addition {
    confirmation: PublicKeyCredential,
    credential: RegisterPublicKeyCredential,
}

/// The fresh sign-in that allows removing a passkey.
#[derive(Deserialize)]
struct Removal {
    confirmation: PublicKeyCredential,
}

/// Shows the user's passkeys, with the challenges to sign in afresh and to create one more.
pub async fn index(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let (rows, held): (Vec<_>, Vec<_>) = Passkey::of(&user).await?.into_iter().unzip();
    let (confirm, confirm_state) = Passkey::start_confirming(&webauthn, &held)?;
    let (add, add_state) = Passkey::start_adding(&webauthn, &user, &held).await?;
    session.put(
        CEREMONY,
        Ceremony {
            confirm: confirm_state,
            add: add_state,
        },
    );
    let passkeys: Vec<_> = rows
        .iter()
        .zip(&held)
        .map(|(row, credential)| {
            json!({
                "id": row.id,
                "created": row.created_at,
                "used": row.used_at,
                "backedUp": backed_up(credential),
            })
        })
        .collect();

    Ok(inertia::render(
        "Account/Passkeys",
        props! {
            shell => home::shell(&user).await?,
            passkeys => passkeys,
            confirm => confirm,
            add => add,
        },
    ))
}

/// Adds a passkey after a fresh sign-in with one the user holds (ASVS 5.0 7.5.1).
///
/// The body holds both answers as `PublicKeyCredential.toJSON()` gives them: `confirmation` to the
/// sign-in challenge and `credential` to the creation challenge of the page.
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let ceremony = session.pull::<Ceremony>(CEREMONY);
    let (Some(body), Some(ceremony)) = (answer::<Addition>(&request), ceremony) else {
        laravel::validation::invalid!(credential => "passkey");
    };
    let added = async {
        Passkey::confirm(&webauthn, &user, &body.confirmation, &ceremony.confirm).await?;
        Passkey::add(&webauthn, &user, &body.credential, &ceremony.add).await
    };

    match added.await {
        Ok(_) => Ok(redirect!(index)),
        Err(error) if error.status() == 422 => laravel::validation::invalid!(credential => "passkey"),
        Err(error) => Err(error),
    }
}

/// Removes a passkey of the user after a fresh sign-in, never the last one.
///
/// The body holds `confirmation`, the answer to the page's sign-in challenge.
pub async fn destroy(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    Params(passkey): Params<i64>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let ceremony = session.pull::<Ceremony>(CEREMONY);
    let (Some(body), Some(ceremony)) = (answer::<Removal>(&request), ceremony) else {
        laravel::validation::invalid!(credential => "passkey");
    };
    let removed = async {
        Passkey::confirm(&webauthn, &user, &body.confirmation, &ceremony.confirm).await?;
        Passkey::remove(&user, passkey).await
    };

    match removed.await {
        Ok(()) => Ok(redirect!(index)),
        Err(error) if matches!(error.downcast_ref(), Some(PasskeyError::Last)) => {
            laravel::validation::invalid!(credential => "lastPasskey")
        }
        Err(error) if error.status() == 422 => laravel::validation::invalid!(credential => "passkey"),
        Err(error) => Err(error),
    }
}
