// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::container::Inject;
use laravel::inertia::Page;
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::passkey_sign_in;
use crate::models::Vereniging;

/// Shows the vereniging's own sign-in link: the passkey prompt, for its accounts only.
pub async fn show(Params(slug): Params<String>, webauthn: Inject<Webauthn>, session: Session) -> laravel::Result<Page> {
    let vereniging = Vereniging::by_slug(&slug).await?;

    passkey_sign_in::prompt(&webauthn, &session, Some(&vereniging))
}
