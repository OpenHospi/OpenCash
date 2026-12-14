// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};
use sentry::{ClientInitGuard, ClientOptions};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
        // Sentry must start in a boot hook, not in `main`, to capture handler panics.
        // The DSN comes from SENTRY_DSN; without it the client stays disabled.
        .with_services(|app| {
            app.singleton(|_| async {
                let mut options = ClientOptions::new()
                    .send_default_pii(false)
                    .maybe_release(sentry::release_name!());
                if let Ok(environment) = std::env::var("APP_ENV") {
                    options = options.environment(environment);
                }
                Ok(sentry::init(options))
            });
        })
        .booted(|app| async move { app.resolve::<ClientInitGuard>().await.map(drop) })
}

pub fn create() -> Application {
    configure().create()
}
