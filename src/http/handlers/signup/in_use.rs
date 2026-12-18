// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The page for a KvK number that an administration in OpenCash holds already.

use laravel::inertia::{self, Page as InertiaPage, props};

use super::Page;

/// Says the vereniging uses OpenCash already, and points to its penningmeester and to sign-in.
pub async fn show() -> InertiaPage {
    inertia::render("Auth/Signup", props! { page => "inUse", step => Page::Kvk.step() })
}
