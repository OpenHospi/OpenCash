// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

use laravel::foundation::ApplicationBuilder;
use laravel::head::Head;
use laravel::{Application, inertia};
use sentry::{ClientInitGuard, ClientOptions};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    // NOTE: RFC 10024 §4: aws-lc-rs offers X25519MLKEM768 first; laravel-rust installs ring (no ML-KEM) unless a
    // provider is already installed. An Err means one is: ours, from an earlier call in the same test process.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        // The default template joins with a middle dot, which the owner does not want (2026-12-16).
        .with_head(|head, config| {
            head.defaults(Head::new().title_template(format!("%s - {}", config.app.name)));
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
