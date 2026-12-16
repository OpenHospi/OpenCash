// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::broadcast::Channels;

pub fn routes(channel: &mut Channels) {
    channel.private("example-channel", async || true);
}
