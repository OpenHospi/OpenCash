// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticated, Authorizable};
use laravel::container::Inject;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::sign_in_settings;
use crate::models::{Dns, DomainError, IntegrationPolicy, SignInDomain, User};

/// A mail domain the vereniging wants to route to its issuer.
#[laravel::input]
#[validate(authenticated)]
pub struct DomainForm {
    #[transform(lowercase)]
    #[validate(required.message("required"), max_length(253).message("domain"))]
    domain: String,
}

/// Adds a domain, which waits for its TXT record.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<DomainForm>,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    match SignInDomain::add(&user, &form.domain).await {
        Ok(_) => Ok(redirect!(sign_in_settings::index)),
        Err(error) => match error.downcast_ref::<DomainError>() {
            Some(DomainError::Public) => invalid!(domain => "domainPublic"),
            Some(DomainError::NoIssuer) => invalid!(domain => "domainNoIssuer"),
            Some(_) => invalid!(domain => "domain"),
            None => Err(error),
        },
    }
}

/// Checks a domain's TXT record and lets it route once it holds the token.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(domain): Params<i64>,
    dns: Inject<dyn Dns>,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    match SignInDomain::verify(&user, domain, &*dns).await {
        Ok(_) => Ok(redirect!(sign_in_settings::index)),
        Err(error) => match error.downcast_ref::<DomainError>() {
            Some(DomainError::Taken) => invalid!(domain => "domainTaken"),
            Some(DomainError::NoIssuer) => invalid!(domain => "domainNoIssuer"),
            Some(_) => invalid!(domain => "domainNotProven"),
            None => Err(error),
        },
    }
}

/// Removes a domain, which no longer routes.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(domain): Params<i64>,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    SignInDomain::remove(&user, domain).await?;

    Ok(redirect!(sign_in_settings::index))
}
