// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{PasskeyRegistration, Webauthn};

use crate::models::{Passkey, User, UserId, Vereniging, VerenigingId};

pub(crate) const ENROLMENT: &str = "enrolment";

/// An enrolment that waits for the authenticator.
#[derive(Serialize, Deserialize)]
pub(crate) struct Enrolment {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub state: PasskeyRegistration,
}

/// Opens the invitation link: it confirms the address and asks for the first passkey.
///
/// The route checks the signature and its expiry; a user who already has a passkey gets a `410`.
pub async fn show(
    Params((slug, user)): Params<(String, UserId)>,
    webauthn: Inject<Webauthn>,
    session: Session,
) -> laravel::Result<Page> {
    let vereniging = Vereniging::by_slug(&slug).await?;
    let options = vereniging
        .id
        .scope(async || {
            let user = User::find(user).await?.or_abort(404)?;
            let (options, state) = Passkey::start_enrolment(&webauthn, &user).await?;
            session.put(
                ENROLMENT,
                Enrolment {
                    vereniging: vereniging.id,
                    user: user.id,
                    state,
                },
            );

            Ok(options)
        })
        .await?;

    Ok(inertia::render(
        "Auth/Enrol",
        props! {
            vereniging => vereniging.name,
            options => options,
        },
    ))
}
