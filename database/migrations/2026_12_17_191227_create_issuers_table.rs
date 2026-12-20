// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.4 (#45): a sign-in domain routes only once its vereniging proved it by
// DNS TXT, and then for that vereniging alone (ASVS 5.0 6.8.1). The policy `sign_in` shows a guest's
// sign-in the one verified row whose domain the transaction names.
const RULES: &str = "
CREATE UNIQUE INDEX sign_in_domains_verified_unique ON sign_in_domains (domain) WHERE verified_at IS NOT NULL;

ALTER TABLE issuers ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON issuers USING (vereniging_id = current_vereniging());

ALTER TABLE sign_in_domains ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON sign_in_domains USING (vereniging_id = current_vereniging());
CREATE POLICY sign_in ON sign_in_domains FOR SELECT
    USING (verified_at IS NOT NULL AND domain = current_setting('opencash.sign_in_domain', true));
";

// The OIDC issuer a vereniging signs in with, as its discovery document gave it, and the domains that
// route to it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("issuers", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("kind");
            // The `issuer` of the discovery document, which every ID token's `iss` must equal.
            table.text("issuer");
            table.text("authorization_endpoint");
            table.text("token_endpoint");
            table.text("userinfo_endpoint");
            table.text("jwks_uri");
            // The ID token algorithms the issuer offers that OpenCash accepts (#80).
            table.jsonb("algorithms");
            // RFC 9207 section 3: the issuer promised the `iss` parameter on every response.
            table.boolean("sends_iss").default(false);
            table.text("client_id");
            // Encrypted under the vereniging's key as record `issuers/<id>/client_secret`.
            table.binary("client_secret");
            // Congressus's `bank` scope, asked only while the vereniging prefills the IBAN.
            table.boolean("prefill_iban").default(false);
            // Whether the issuer lists `offline_access` in its discovery document, and whether its
            // last sign-in gave a refresh token (null before the first one).
            table.boolean("offline_access").default(false);
            table.boolean("refresh_tokens").nullable();
            // The first sign-in through the issuer since it was connected; until then it is not
            // listed and its domains do not route.
            table.timestamp_tz("confirmed_at").nullable();
            // Whether the last sign-in through the issuer vouched for the address (null before one).
            table.boolean("vouches_email").nullable();
            table.timestamps_tz();
            table.unique(["vereniging_id"]);
            table.check("issuers_kind_check", db::raw!("kind IN ('congressus', 'generic')"));
            table.check(
                "issuers_https_check",
                db::raw!(
                    "issuer LIKE 'https://%' AND authorization_endpoint LIKE 'https://%'
                     AND token_endpoint LIKE 'https://%' AND userinfo_endpoint LIKE 'https://%'
                     AND jwks_uri LIKE 'https://%'"
                ),
            );
        })
        .await?;
    tx.schema()
        .create("sign_in_domains", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("domain");
            // The value the TXT record must hold; it proves control, it opens nothing.
            table.text("token");
            table.timestamp_tz("verified_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.unique(["vereniging_id", "domain"]);
            table.check(
                "sign_in_domains_domain_check",
                db::raw!("domain = lower(domain) AND domain ~ '^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$'"),
            );
        })
        .await?;
    // The schema builder has no partial index or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
