// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::site::Site;
use crate::http::handlers::home;
use crate::http::middleware::sign_in_scope::SIGNED_IN;
use crate::http::middleware::{SignedIn, session_ends_in};
use crate::models::Locale;
use crate::models::{SignInAccount, User};

pub struct HandleInertiaRequests;

/// The language a page's address asks for.
#[laravel::query]
struct Language {
    lang: Option<Locale>,
}

impl inertia::Middleware for HandleInertiaRequests {
    /// Shares the locale, the session's time left, where links to the site and the app start and
    /// the response's CSP nonce with every page, and the frame of the app with
    /// every page of a signed-in user with the verenigingen of the user's address, built when the page
    /// renders.
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let session = request.session()?;
        let config = laravel::config();
        // A public page's English address carries `?lang=en`, so a crawler without a session reads it
        // in English and a visitor keeps the language on the next page.
        if let Some(locale) = request.query::<Language>().await?.lang {
            session.put("locale", locale);
        }
        let mut shared = props! {
            locale => Locale::of(request),
            sessionEndsIn => session_ends_in(session)?,
            hosts => config.section::<Site>().links(&config.app.url, &request.host()),
            // The SSR server renders the page apart from the root view, so the inline scripts Base
            // UI renders before hydration take the nonce from the page (`app.tsx`).
            cspNonce => laravel::view::csp_nonce(),
        };
        // Only a safe request renders a page of the app; a write redirects, or renders the error
        // page, which stands outside the frame. The frame is read in the vereniging the sign-in
        // scopes the request to, so only that vereniging's own user gets one.
        if request.method().is_safe()
            && let Some(signed_in) = session.get::<SignedIn>(SIGNED_IN)
            && let Some(user) = request.user::<User>().await?
            && user.vereniging_id == signed_in.vereniging
        {
            if let Some(address) = user.sign_in_index.clone() {
                let here = user.vereniging_id;
                shared.insert(
                    "memberships",
                    inertia::lazy(async move || {
                        Ok::<_, laravel::Error>(
                            SignInAccount::of(&address)
                                .await?
                                .into_iter()
                                .map(|account| {
                                    let current = account.vereniging_id == here;
                                    json!({ "id": account.vereniging_id, "name": account.name, "logo": account.logo, "current": current })
                                })
                                .collect::<Vec<_>>(),
                        )
                    }),
                );
            }
            shared.insert("shell", inertia::lazy(async move || home::shell(&user).await));
        }

        Ok(shared)
    }

    // NOTE: ASVS 5.0 14.3.1: the back button shows no page of a session that ended, because every
    // sign-out clears the history key (laravel-rust 0.4 inertia.md, "History encryption").
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
