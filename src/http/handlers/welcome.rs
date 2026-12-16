// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::{self, Page};

pub async fn show() -> Page {
    inertia::render("Welcome", ())
}
