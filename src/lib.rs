// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

mod app;
pub mod audit_anchors;
pub mod config;
pub mod congressus;
mod console;
pub mod encryption;
pub mod google_workspace;
pub mod http;
pub mod integrations;
pub mod kvk;
pub mod legal_pdf;
pub mod listeners;
pub mod mail;
pub mod mcp;
pub mod models;
pub mod mollie;
pub mod oidc;
pub mod outbound;
pub mod pdf;
pub mod ponto;
pub mod recommand;
pub mod routes;
pub mod rules;
pub mod scan;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod telemetry;
pub mod testing;
pub mod vies;

pub use app::{configure, create};
