// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::sync::Arc;

use laravel::config::app::Environment;
use laravel::config::mail::MailerConfig;
use laravel::config::session::Driver;
use laravel::crypt::Cipher;
use laravel::foundation::ApplicationBuilder;
use laravel::head::Head;
use laravel::http::layer;
use laravel::{Application, inertia};
use sentry::protocol::{Event, Exception, Frame, Level, Stacktrace};
use sentry::{ClientInitGuard, ClientOptions};
use tower_http::compression::CompressionLayer;

use crate::config::admin::AdminDashboard;
use crate::config::proxies::TrustedProxies;
use crate::config::services::{ClamdSocket, OpenBao};
use crate::config::site::{Hosts, Site};
use crate::http::middleware::{
    ContentSecurityPolicy, HandleInertiaRequests, keep_admin_apart, read_uploads, scope_to_vereniging,
};
use crate::mail::{SmtpRelay, SmtpTransport};
use crate::models::{Decoding, Dns, SystemDns, Users};
use crate::ponto::PontoClient;
use crate::scan::{Clamd, MAX_SCAN_TIME};
use crate::{routes, telemetry};

laravel::db::migrations!(fn migrations = "database/migrations");

// NOTE: RFC 10024 §4: X25519MLKEM768 comes from the process-wide rustls provider, which laravel-rust
// 0.4 sets to aws-lc-rs with post-quantum key exchange preferred when the application is created
// (`laravel-rust-core` `tls::install_crypto_provider`); tests/it/tls.rs holds it to that.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        // The relay's variables are read only for MAIL_MAILER=smtp, so `log` runs without them.
        .with_config(|config, env| {
            // NOTE: NIST SP 800-38D; laravel-rust 0.4 encryption.md, "Configuration": cookies and
            // sessions default to AES-256-CBC, so OpenCash fixes AES-256-GCM and refuses another.
            assert!(
                env.get::<String>("APP_CIPHER").is_none() || config.app.cipher == Cipher::Aes256Gcm,
                "APP_CIPHER must be AES-256-GCM"
            );
            config.app.cipher = Cipher::Aes256Gcm;
            // NOTE: ASVS 5.0 3.3.1 and 3.3.3: over https the session cookie carries the `__Host-`
            // prefix, so the browser holds it Secure, at Path=/ and to its own host only.
            if config.app.url.starts_with("https://") {
                config.session.cookie = format!("__Host-{}", config.session.cookie);
                config.session.secure = Some(true);
                config.session.path = "/".to_owned();
            }
            if let Some(address) = env.get::<String>("OPENBAO_ADDR") {
                assert!(
                    OpenBao::reachable_safely(&address, &config.app.env),
                    "OPENBAO_ADDR must be https, or plain http to a loopback address under APP_ENV=local or testing"
                );
            }
            // NOTE: #722 (owner, 2026-12-18): the team hears of every signup, so production starts
            // only with a valid team address; elsewhere no such mail goes out without one.
            let notify = env.get::<String>("ADMIN_NOTIFY_ADDRESS").filter(|address| !address.is_empty());
            assert!(
                notify.as_deref().is_none_or(|address| address.parse::<lettre::Address>().is_ok())
                    && (notify.is_some() || !matches!(config.app.env, Environment::Production)),
                "ADMIN_NOTIFY_ADDRESS must name the team's address under APP_ENV=production"
            );
            if config.mail.default == "smtp" {
                let relay = SmtpRelay::from_env(env);
                assert!(
                    relay.ca_file.is_none() || !matches!(config.app.env, Environment::Production),
                    "MAIL_CA_FILE is for a local relay and is refused under APP_ENV=production"
                );
                let relay = MailerConfig::custom("smtp").settings(relay);
                config.mail.add_mailer("smtp", relay);
            }
        })
        // The default template joins with a middle dot, which the owner does not want (2026-12-16).
        .with_head(|head, config| {
            // Only the public site asks search engines in (site.rs); the app and the dashboard stay out.
            head.defaults(
                Head::new()
                    .title_template(format!("%s - {}", config.app.name))
                    .hidden_from_robots(),
            );
        })
        .with_auth(|auth, config| {
            // NOTE: ASVS 5.0 7.4.1: sign-out must end the session on the server, and a cookie
            // session would also let a WebAuthn challenge be replayed (webauthn-rs 0.6, "Serialisation").
            assert!(
                !matches!(config.session.driver, Driver::Cookie),
                "SESSION_DRIVER must keep sessions on the server, never in the cookie"
            );
            // NOTE: RFC 6265 5.3 step 6: a cookie without Domain goes back to its own host only, so
            // the app's session never reaches the admin dashboard's host, nor the other way round.
            assert!(
                config.session.domain.is_none(),
                "SESSION_DOMAIN must stay unset, so the app and the admin dashboard never share a session"
            );
            auth.session::<Users>();
        })
        .with_routing(|routing, config| {
            // NOTE: laravel-rust 0.4 routing.md, "Domain routing": the dashboard's own host matches
            // its routes first; Google takes plain http redirects to `localhost` only, so a local
            // server without ADMIN_HOST serves the dashboard under /admin (owner, 2026-12-17).
            match config.section::<AdminDashboard>().host() {
                Some(host) => {
                    let host = host.to_owned();
                    routing.web(move |route| {
                        route.domain(&host).group(|route| {
                            routes::admin::routes(route);
                            routes::admin::callback(route);
                        });
                    });
                }
                None => {
                    assert!(
                        matches!(config.app.env, Environment::Local | Environment::Testing),
                        "ADMIN_HOST must name the admin dashboard's host outside APP_ENV=local"
                    );
                    routing.web(|route| {
                        route.prefix("/admin").group(routes::admin::routes);
                        routes::admin::callback(route);
                    });
                }
            }
            // NOTE: owner, 2026-12-20 (#1243): the site and the vereniging's app each answer on their
            // own host only, so the app's session cookie and headers stay on the app's origin.
            match config.section::<Site>().hosts(&config.app.url) {
                Some(Hosts { site, app }) => {
                    let (web, api, oauth) = (app.clone(), app.clone(), app);
                    routing
                        .web(move |route| {
                            route.domain(&site).group(|route| {
                                routes::web::shared(route);
                                routes::web::site(route);
                            });
                            route.domain(&web).group(|route| {
                                routes::web::shared(route);
                                routes::web::app(route);
                                route.redirect("/", "/sign-in");
                            });
                            routes::web::fallback(route);
                        })
                        .api(move |route| route.domain(&api).group(routes::api::routes))
                        .routes(move |route| route.domain(&oauth).group(routes::oauth::routes));
                }
                None => {
                    assert!(
                        matches!(config.app.env, Environment::Local | Environment::Testing),
                        "SITE_URL must name the public site, on a host other than APP_URL's, outside APP_ENV=local"
                    );
                    routing
                        .web(|route| {
                            routes::web::shared(route);
                            routes::web::site(route);
                            routes::web::app(route);
                            routes::web::fallback(route);
                        })
                        .api(routes::api::routes)
                        .routes(routes::oauth::routes);
                }
            }
            routing.channels(routes::channels::routes).health("/up");
            if config.app.env.is_local() {
                routing.web(routes::fixtures::routes);
            }
        })
        // NOTE: laravel-rust 0.4 errors.md, "Reporting errors": `report_all` receives every 5xx
        // failure of a handler, a console command or a queued job, and caught panics too.
        .with_errors(|errors, _| {
            errors.capture_backtraces(true).report_all(|error| {
                sentry::capture_event(failure_event(error));
            });
        })
        .with_logging(|logging, config| {
            let provider = telemetry::tracer_provider(config).expect("the OTEL_* exporter settings are valid");
            if let Some(provider) = provider {
                logging.tracer_provider(provider);
            }
        })
        .with_middleware(|middleware, config| {
            // NOTE: laravel-rust 0.4 middleware.md, "Trusting proxies": `*` trusts whoever calls the
            // app, so a client that reaches it directly could pick its own address and slip the
            // per-address sign-in limit (ASVS 5.0 2.4.1); only named proxies are trusted.
            let proxies = &config.section::<TrustedProxies>().addresses;
            assert!(
                !proxies.iter().any(|proxy| proxy == "*"),
                "TRUSTED_PROXIES must name the proxy's addresses, never *"
            );
            middleware.trust_proxies(proxies);
            // NOTE: laravel-rust 0.4 middleware.md, "Trusting hosts": production answers only
            // `APP_URL`'s host and its subdomains, so the site's and the dashboard's hosts are named.
            if let Some(Hosts { site, app }) = config.section::<Site>().hosts(&config.app.url) {
                let admin = config.section::<AdminDashboard>().host().map(str::to_owned);
                middleware.trust_hosts([site, app].into_iter().chain(admin));
            }
            // NOTE: laravel-rust 0.4 middleware.md, "Tower layers": the app serves the built assets
            // itself, and a phone on a slow network waits on their size (#1255).
            middleware.append(layer(CompressionLayer::new()));
            middleware.append(ContentSecurityPolicy {
                header: if config.app.debug {
                    "content-security-policy-report-only"
                } else {
                    "content-security-policy"
                },
            });
            middleware.web(|web| {
                web.append(keep_admin_apart)
                    .append(read_uploads)
                    .append(scope_to_vereniging)
                    .append(inertia::middleware(HandleInertiaRequests));
            });
            middleware.api(|api| {
                api.append(keep_admin_apart);
            });
        })
        // NOTE: laravel-rust 0.4 logging.md, "Sentry": the client starts in a boot hook so it reads
        // SENTRY_DSN from `.env`; without a DSN it stays disabled.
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
            app.instance(Decoding::default());
            app.singleton(async |app| Ok(Clamd::new(&app.config().section::<ClamdSocket>().path, MAX_SCAN_TIME)));
            // The TXT lookups that prove a sign-in domain (ARCHITECTURE 4.4); tests swap in their own.
            app.singleton_as(async |_| Ok(Arc::new(SystemDns::new()?) as Arc<dyn Dns>));
            app.mail().extend("smtp", async |_, mailer| {
                let relay = mailer.settings::<SmtpRelay>()?;
                Ok(SmtpTransport::new(relay, relay.tls()?)?)
            });
        })
        .booted(|app| async move {
            app.resolve::<ClientInitGuard>().await?;
            // A Ponto setting that is missing or a certificate that does not read stops the server.
            app.resolve::<PontoClient>().await.map(drop)
        })
}

/// The Sentry event of a failure: its type, status and stack frames. Error messages can carry
/// ledger or personal data, so no message, cause or request field goes into the event.
fn failure_event(error: &laravel::Error) -> Event<'static> {
    // Sentry wants the oldest call first, and `frames` gives the most recent first.
    let frames = error
        .frames()
        .into_iter()
        .rev()
        .map(|frame| Frame {
            function: frame.function,
            filename: frame.file,
            lineno: frame.line.map(u64::from),
            colno: frame.column.map(u64::from),
            in_app: Some(frame.in_app),
            ..Frame::default()
        })
        .collect();
    let exception = Exception {
        ty: error.type_name().to_owned(),
        value: Some(error.status().to_string()),
        stacktrace: Some(Stacktrace {
            frames,
            ..Stacktrace::default()
        }),
        ..Exception::default()
    };

    Event {
        level: Level::Error,
        exception: vec![exception].into(),
        ..Event::default()
    }
}

pub fn create() -> Application {
    configure().create()
}
