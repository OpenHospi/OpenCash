// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::sync::{Arc, LazyLock, Mutex};

use app::telemetry::RouteOnly;
use laravel::testing::prelude::*;
use opentelemetry::trace::SpanKind;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::trace::{SdkTracerProvider, SpanData, SpanExporter};

#[derive(Debug, Clone, Default)]
struct Exported(Arc<Mutex<Vec<SpanData>>>);

impl SpanExporter for Exported {
    async fn export(&self, batch: Vec<SpanData>) -> OTelSdkResult {
        self.0.lock().expect("the span list is not poisoned").extend(batch);
        Ok(())
    }
}

// Installing the logger sets the process's subscriber, so every test of the binary exports here;
// the markers below are this file's own.
static EXPORTED: LazyLock<Exported> = LazyLock::new(Exported::default);

const SLUG: &str = "pietje-puk-5c1e";
const USER: &str = "8675309";
const EMAIL: &str = "pietje.puk.5c1e@example.test";

fn traced() -> Application {
    app::testing::configure()
        .with_config(|config, _| config.logging.channels.clear())
        .with_logging(|logging, _| {
            let exporter = RouteOnly(EXPORTED.clone());
            logging.tracer_provider(SdkTracerProvider::builder().with_simple_exporter(exporter).build());
        })
        .create()
}

// NOTE: ASVS 5.0 16.2.5 and AVG art. 5 lid 1 onder c: a trace names the route a request took,
// never the id, query string or e-mail address it carried.
#[laravel::test(app = traced)]
async fn a_request_trace_carries_the_route_and_no_personal_data(app: Application) {
    let _logs = app.init_logging().expect("the logger installs");

    app.get(format!("/invitations/{USER}?vereniging={SLUG}&email={EMAIL}"))
        .await
        .assert_forbidden();
    app.post("/sign-in").form([("email", EMAIL)]).await;

    let spans = EXPORTED.0.lock().expect("the span list is not poisoned").clone();
    let server: Vec<_> = spans
        .iter()
        .filter(|span| span.span_kind == SpanKind::Server)
        .map(|span| span.name.as_ref())
        .collect();
    assert!(server.contains(&"GET /invitations/{user}"), "{server:?}");
    assert!(server.contains(&"POST /sign-in"), "{server:?}");
    assert!(
        spans.iter().any(|span| span
            .attributes
            .iter()
            .any(|attribute| attribute.key.as_str() == "code.module.name")),
        "the spans place their code by module"
    );
    for span in &spans {
        let sent = format!("{} {:?} {:?}", span.name, span.attributes, span.events.events);
        for kept_out in [
            SLUG,
            USER,
            EMAIL,
            "pietje",
            "url.path",
            "cache.key",
            "code.file.path",
            ".cargo",
        ] {
            assert!(!sent.contains(kept_out), "a span holds {kept_out}: {sent}");
        }
    }
}
