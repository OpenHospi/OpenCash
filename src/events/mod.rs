// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

use laravel::event::Event;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}
