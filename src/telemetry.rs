// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The OTLP export of the traces, which names a request by its route template only.

use std::collections::HashMap;
use std::time::Duration;

use laravel::config::Config;
use laravel::config::opentelemetry::Sampler as Configured;
use opentelemetry::KeyValue;
use opentelemetry_otlp::{ExporterBuildError, WithExportConfig, WithHttpConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::resource::TelemetryResourceDetector;
use opentelemetry_sdk::trace::{Sampler, SdkTracerProvider, SpanData, SpanExporter};

/// Attributes that hold a filled-in path or a cache key, which can quote an id, an e-mail address
/// or a client's IP address, and the source file path, which names the build machine's home
/// folder; `code.module.name` and `code.line.number` still place the code.
const LEFT_OUT: [&str; 4] = ["url.path", "path", "cache.key", "code.file.path"];

/// What takes the place of the path of a request that matched no route.
const UNROUTED: &str = "(no route)";

/// Returns the tracer provider for the OTLP exporter the `OTEL_*` variables configure, as
/// laravel-rust builds its own, with [`RouteOnly`] in front of the exporter; `None` when they
/// set no endpoint.
///
/// # Errors
///
/// Returns an error when the exporter's settings are invalid.
pub fn tracer_provider(config: &Config) -> Result<Option<SdkTracerProvider>, ExporterBuildError> {
    let otel = &config.opentelemetry;
    let Some(endpoint) = &otel.endpoint else {
        return Ok(None);
    };
    // The config holds decoded values and `with_headers` decodes them again.
    let headers: HashMap<String, String> = otel
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.replace('%', "%25")))
        .collect();
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_endpoint(endpoint)
        .with_headers(headers)
        .build()?;
    let service_name = otel
        .service_name
        .as_ref()
        .or_else(|| {
            otel.resource_attributes
                .get("service.name")
                .filter(|name| !name.is_empty())
        })
        .unwrap_or(&config.app.name)
        .clone();
    let resource = Resource::builder_empty()
        .with_detector(Box::new(TelemetryResourceDetector))
        .with_attributes(
            otel.resource_attributes
                .iter()
                .map(|(key, value)| KeyValue::new(key.clone(), value.clone())),
        )
        .with_service_name(service_name)
        .build();
    let sampler = match otel.sampler {
        Configured::AlwaysOn => Sampler::AlwaysOn,
        Configured::AlwaysOff => Sampler::AlwaysOff,
        Configured::TraceIdRatio(ratio) => Sampler::TraceIdRatioBased(ratio),
        Configured::ParentBasedAlwaysOn => Sampler::ParentBased(Box::new(Sampler::AlwaysOn)),
        Configured::ParentBasedAlwaysOff => Sampler::ParentBased(Box::new(Sampler::AlwaysOff)),
        Configured::ParentBasedTraceIdRatio(ratio) => Sampler::ParentBased(Box::new(Sampler::TraceIdRatioBased(ratio))),
    };

    Ok(Some(
        SdkTracerProvider::builder()
            .with_batch_exporter(RouteOnly(exporter))
            .with_resource(resource)
            .with_sampler(sampler)
            .build(),
    ))
}

/// A span exporter that leaves out the filled-in path of a request and every cache key, and
/// writes the route template where an event's name quotes the path.
// NOTE: ASVS 5.0 16.2.5 and AVG art. 5 lid 1 onder c: laravel-rust 0.4 exports a request's path
// as written (tracing.md, "What's traced"), and a path such as /invitations/{user} names a user.
#[derive(Debug)]
pub struct RouteOnly<E>(pub E);

impl<E: SpanExporter> SpanExporter for RouteOnly<E> {
    async fn export(&self, mut batch: Vec<SpanData>) -> OTelSdkResult {
        batch.iter_mut().for_each(route_only);
        self.0.export(batch).await
    }

    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.0.shutdown_with_timeout(timeout)
    }

    fn force_flush(&self) -> OTelSdkResult {
        self.0.force_flush()
    }

    fn set_resource(&mut self, resource: &Resource) {
        self.0.set_resource(resource);
    }
}

fn route_only(span: &mut SpanData) {
    let attribute = |key: &str| {
        span.attributes
            .iter()
            .find(|attribute| attribute.key.as_str() == key)
            .map(|attribute| attribute.value.to_string())
    };
    let filled = attribute("url.path").filter(|path| path != "/");
    let route = attribute("http.route").unwrap_or_else(|| UNROUTED.to_owned());
    span.attributes
        .retain(|attribute| !LEFT_OUT.contains(&attribute.key.as_str()));
    for event in &mut span.events.events {
        event
            .attributes
            .retain(|attribute| !LEFT_OUT.contains(&attribute.key.as_str()));
        if let Some(filled) = filled.as_deref()
            && event.name.contains(filled)
        {
            event.name = event.name.replace(filled, &route).into();
        }
    }
}
