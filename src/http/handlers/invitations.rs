// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::{PasskeyRegistration, Webauthn};

use crate::models::{Invitation, InvitationId, Passkey, User, UserId, Vereniging, VerenigingId};

pub(crate) const ENROLMENT: &str = "enrolment";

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

/// Opens the invitation link: it confirms the address and asks for the first passkey.
///
/// The route checks the signature and its expiry; a link that a later invitation voided, or of a
/// user who already has a passkey, gets a `410`.
pub async fn show(
    Params((slug, user)): Params<(String, UserId)>,
    Query(link): Query<Link>,
    webauthn: Inject<Webauthn>,
    session: Session,
) -> laravel::Result<Page> {
    let vereniging = Vereniging::by_slug(&slug).await?;
    let options = vereniging
        .id
        .scope(async || {
            let invitation = Invitation::open(user, link.invitation).await?;
            let user = User::find_or_fail(user).await?;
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
