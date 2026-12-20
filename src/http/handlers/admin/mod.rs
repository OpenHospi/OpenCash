// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The platform admin dashboard: metadata of the verenigingen only, never their bookkeeping
//! (`docs/ARCHITECTURE.md` 4.1). Its routes run on the admin database user's own connection.

pub mod aanmeldingen;
pub mod approvals;
pub mod google;
pub mod holds;
pub mod kvk_number_approvals;
pub mod kvk_number_rejections;
pub mod logo_approvals;
pub mod logo_rejections;
pub mod logos;
pub mod notices;
pub mod objection_decisions;
pub mod objections;
pub mod questions;
pub mod rejections;
pub mod sign_in;
pub mod signups;
pub mod storage;
pub mod suspensions;
pub mod takeovers;
pub mod verenigingen;
