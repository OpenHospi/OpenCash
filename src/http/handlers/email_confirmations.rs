// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The link that confirms a new e-mail address, opened from the e-mail to that address.

use laravel::inertia::{self, Page, props};
use laravel::mail::Address;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use crate::http::handlers::sign_in;
use crate::mail::PasskeyChangedMail;
use crate::models::{MailKind, PasskeyChange, ProfileError, User, UserId, Vereniging, VerenigingId};

const CONFIRMED: &str = "email_confirmed";

/// The vereniging and the moment of the request a link carries, covered by its signature.
#[laravel::query]
pub struct Link {
    vereniging: VerenigingId,
    asked: i64,
}

/// Shows the new address with the button that confirms it, or that it is confirmed. The route
/// checks the signature and its expiry; a link a later request voided gets a `410`.
// NOTE: the page asks a click, so a mail scanner that opens the link changes nothing.
pub async fn show(
    Params(user): Params<UserId>,
    Query(link): Query<Link>,
    session: Session,
    request: Request,
) -> laravel::Result<Page> {
    if session.pull::<bool>(CONFIRMED) == Some(true) {
        return Ok(inertia::render(
            "Account/EmailConfirmation",
            props! { email => None::<String>, action => None::<String> },
        ));
    }
    let email = link
        .vereniging
        .scope(async || {
            let user = User::awaiting_email(user, link.asked)
                .await?
                .ok_or(ProfileError::Voided)?;
            user.decrypt_pending_email().await
        })
        .await?;

    Ok(inertia::render(
        "Account/EmailConfirmation",
        props! { email => email, action => Some(request.full_url()) },
    ))
}

/// Makes the new address the account's e-mail address and tells the old address.
pub async fn update(
    Params(user): Params<UserId>,
    Query(link): Query<Link>,
    session: Session,
) -> laravel::Result<Redirect> {
    let changed = link
        .vereniging
        .scope(async || match User::confirm_email(user, link.asked).await {
            Ok(old) => {
                let user = User::find_or_fail(user).await?;
                let name = user.person().await?.name;
                let vereniging = Vereniging::find_or_fail(link.vereniging).await?.name;
                let notice = PasskeyChangedMail::new(
                    user.language().await?,
                    PasskeyChange::EmailChanged,
                    &name,
                    &vereniging,
                    url::route(sign_in::show, ())?,
                )?;
                Ok(Some((old, notice)))
            }
            Err(error) if matches!(error.downcast_ref(), Some(ProfileError::Taken)) => Ok(None),
            Err(error) => Err(error),
        })
        .await?;
    let Some((old, notice)) = changed else {
        invalid!(email => "emailTaken");
    };
    // NOTE: ASVS 5.0 6.3.7: the old address hears that the account's address changed.
    if let Some(mail) = MailKind::PasskeyChanged.to(Address::new(old)).await? {
        mail.send(notice).await?;
    }
    session.put(CONFIRMED, true);

    Ok(Redirect::back())
}
