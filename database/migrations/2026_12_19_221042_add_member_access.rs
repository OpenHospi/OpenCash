// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The member list is the access list (#995): the Congressus member sync makes a user without a
// role for each member of the chosen statuses, who signs in through the vereniging's issuer while
// the switch is on and until the member leaves those statuses. A proven domain with its own switch
// lets the issuer's vouched accounts at that domain in the same way.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            // How the user came in: an invitation, the Congressus member sync, or a proven domain.
            table.text("admitted_by").default("invitation");
            // The proven domain that let the user in; gone with the domain.
            table
                .foreign_id("sign_in_domain_id")
                .nullable()
                .references("sign_in_domains")
                .null_on_delete();
            // When the member sync last found the member outside the chosen statuses.
            table.timestamp_tz("left_at").nullable();
            // When the vereniging's issuer last vouched for the user, by a sign-in or a refresh; a
            // user a proven domain let in signs in with a passkey only shortly after it.
            table.timestamp_tz("issuer_confirmed_at").nullable();
            table.check(
                "users_admitted_by_check",
                db::raw!("admitted_by IN ('invitation', 'congressus', 'domain')"),
            );
        })
        .await?;
    tx.schema()
        .alter("sign_in_domains", |table| {
            // "Iedereen met een @domein-account mag declaraties indienen".
            table.boolean("members_sign_in").default(false);
        })
        .await?;
    tx.schema()
        .alter("relaties", |table| {
            // The member's number at the association ("Lid Id"), encrypted as record
            // `relaties/<id>/member_number`; shown, never a key, because the association may change it.
            table.binary("member_number").nullable();
        })
        .await?;
    tx.schema()
        .alter("congressus_keys", |table| {
            // The member status ids the member sync reads; null for every status that is neither
            // archived nor deceased.
            table.jsonb("member_statuses").nullable();
            // The member statuses in use as the last member sync read them, so the page never calls
            // Congressus; encrypted as record `congressus_keys/<id>/member_status_list`.
            table.binary("member_status_list").nullable();
            // "Leden mogen inloggen en declaraties indienen".
            table.boolean("members_sign_in").default(true);
            // How the last member sync ended, and when it last read every member.
            table.text("member_sync_outcome").nullable();
            table.timestamp_tz("members_synced_at").nullable();
            // Whether Congressus refused the last webhook registration for lack of a right.
            table.boolean("webhook_refused").default(false);
        })
        .await?;

    Ok(())
}
