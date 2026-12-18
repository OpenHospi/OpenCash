// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: #585 (owner, 2026-12-18): an item of "Aan de slag" is done from its own data; only the
// penningmeester's "Overslaan" is stored, as the list of skipped items.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.jsonb("skipped_start_items").default(db::raw!("'[]'::jsonb"));
            table.check(
                "verenigingen_skipped_start_items_check",
                db::raw!(
                    "jsonb_typeof(skipped_start_items) = 'array' AND skipped_start_items <@ '[\"beginbalans\", \"congressus\", \"mollie\", \"bank\", \"bestuur\"]'::jsonb"
                ),
            );
        })
        .await
}
