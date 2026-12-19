// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Mollie Connect: the OAuth flow through which a vereniging connects its own Mollie account, and
//! the calls OpenCash makes on its behalf (`docs/ARCHITECTURE.md` 5.1).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::time::Duration;

use laravel::config::app::Environment;
use laravel::http::client::{self, PendingRequest};
use laravel::time::civil::Date;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::config::mollie::App;
use crate::outbound::{Answer, Api, Unanswered};

// NOTE: Mollie OpenAPI (docs/specs/mollie-api), components.securitySchemes.oAuth: the authorize
// and token endpoints; the API base is its `servers` entry.
const AUTHORIZE: &str = "https://my.mollie.com/oauth2/authorize";
const TOKENS: &str = "https://api.mollie.com/oauth2/tokens";
/// The API; a page of 250 payments is well under a megabyte.
const API: Api = Api {
    base: Cow::Borrowed("https://api.mollie.com/v2"),
    client: None,
    wait: Duration::from_secs(10),
    max_bytes: 8 * 1024 * 1024,
    within: Duration::from_secs(30),
};

/// The permissions a vereniging grants OpenCash.
// NOTE: Mollie OpenAPI, the oAuth security of each call: the bookkeeping scopes, the balance
// report (get-balance-report), profiles and payment links to key a payment, refunds and webhooks
// for the payment.paid subscription. An added scope needs a new authorization.
pub const SCOPES: &str = "payments.read refunds.read settlements.read balances.read balance-reports.read invoices.read organizations.read profiles.read payment-links.read webhooks.read webhooks.write";

/// Why a call to Mollie gave no answer OpenCash can use.
#[derive(Debug, thiserror::Error)]
pub enum MollieError {
    /// Mollie did not answer in time or could not be reached.
    #[error("Mollie could not be reached")]
    Unreachable(#[source] client::Error),
    /// Mollie answered with an error status, such as a refused code or a revoked token.
    #[error("Mollie refused the request with status {0}")]
    Refused(u16),
    /// Mollie's answer is not the document the call expects; the field names it, never a value.
    #[error("Mollie's answer has no valid {0}")]
    Unreadable(&'static str),
}

/// The tokens Mollie issues for a connected account.
#[derive(Deserialize)]
pub struct Tokens {
    /// Valid for an hour.
    pub access_token: String,
    /// Valid until revoked.
    pub refresh_token: String,
    /// The permissions the merchant granted, space-separated.
    pub scope: String,
}

/// What OpenCash calls the Mollie API with: a connected account's access token, or an API key.
pub struct Access {
    token: String,
    testmode: bool,
}

impl Access {
    /// An access token of a connected account, in test mode everywhere but production.
    // NOTE: Mollie OpenAPI, parameter `oauth-testmode`: an organisation-level token reaches test
    // entities only with `testmode=true`; a local or test server never touches live money.
    #[must_use]
    pub fn connected(access_token: String) -> Self {
        Self {
            token: access_token,
            testmode: !matches!(laravel::config().app.env, Environment::Production),
        }
    }

    /// A live access token whatever the environment, for a test of what only live mode reads.
    #[must_use]
    pub fn in_live_mode(access_token: String) -> Self {
        Self {
            token: access_token,
            testmode: false,
        }
    }

    /// A test-mode API key of a website profile, for the live checks against Mollie's test mode;
    /// `None` for any other key, before a request is made.
    // NOTE: Mollie docs "Authentication": API keys come in pairs and the test key (`test_`) works
    // in test mode only; Mollie OpenAPI, parameter `testmode`: such a key sends no `testmode`.
    #[must_use]
    pub fn test_api_key(key: String) -> Option<Self> {
        key.starts_with("test_").then_some(Self {
            token: key,
            testmode: false,
        })
    }

    /// Says whether the access reaches live entities, which settlements always are.
    #[must_use]
    pub fn live(&self) -> bool {
        !self.testmode
    }

    /// Returns the API with the access's token; callers add the method and path, such as
    /// `.get("/organizations/me")`. An operation whose OpenAPI entry defines `testmode` uses
    /// [`Access::api_with_testmode`].
    pub fn api(&self) -> PendingRequest {
        API.request().token(&self.token)
    }

    /// Returns the API with `testmode=true` in test mode, for an operation whose OpenAPI entry
    /// defines the `testmode` or `oauth-testmode` query parameter.
    // NOTE: Mollie OpenAPI, the parameters of each operation: get-payment, list-payment-links and
    // get-payment-link-payments define `testmode`, list-balance-transactions and
    // get-balance-report `oauth-testmode`; get-current-organization, list-profiles,
    // get-settlement and list-invoices define none.
    pub fn api_with_testmode(&self) -> PendingRequest {
        let api = self.api();
        if self.testmode {
            api.query([("testmode", "true")])
        } else {
            api
        }
    }
}

/// The organisation a connected account belongs to.
#[derive(Debug, Deserialize)]
pub struct Organization {
    pub id: String,
    pub name: String,
}

/// An amount as Mollie sends it: a currency and an exact decimal string.
#[derive(Debug, Deserialize)]
pub struct Amount {
    currency: String,
    value: String,
}

impl Amount {
    /// Returns the amount in euro cents.
    ///
    /// # Errors
    ///
    /// Returns [`MollieError::Unreadable`] for another currency than EUR, a value that is no
    /// decimal, or one with a non-zero digit after the cents, which no euro amount has.
    pub fn cents(&self) -> Result<i64, MollieError> {
        let exact = self.ten_thousandths()?;
        if exact % 100 != 0 {
            return Err(MollieError::Unreadable("amount"));
        }

        Ok(exact / 100)
    }

    /// Returns the amount in ten-thousandths of a euro, as the periods of a settlement give it.
    ///
    /// # Errors
    ///
    /// Returns [`MollieError::Unreadable`] for another currency than EUR, a value that is no
    /// decimal, or one with a non-zero digit after the fourth decimal.
    // NOTE: Mollie OpenAPI, schema `amount`: "a string containing an exact monetary amount"; it
    // is read exactly, never through a float.
    pub fn ten_thousandths(&self) -> Result<i64, MollieError> {
        let unreadable = || MollieError::Unreadable("amount");
        if self.currency != "EUR" {
            return Err(unreadable());
        }
        let (negative, digits) = match self.value.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, self.value.as_str()),
        };
        let (euros, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let (places, rest) = fraction.split_at(fraction.len().min(4));
        let decimal = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        if !decimal(euros) || !(places.is_empty() || decimal(places)) || rest.bytes().any(|byte| byte != b'0') {
            return Err(unreadable());
        }
        let total = opencash_money::scaled(euros, places, 4).ok_or_else(unreadable)?;

        Ok(if negative { -total } else { total })
    }
}

/// One page of a Mollie list, newest first.
#[derive(Debug, Deserialize)]
pub struct Page<T> {
    #[serde(rename = "_embedded")]
    embedded: Embedded<T>,
    #[serde(rename = "_links")]
    links: Links,
}

#[derive(Debug, Deserialize)]
struct Embedded<T> {
    #[serde(
        alias = "balance_transactions",
        alias = "payment_links",
        alias = "payments",
        alias = "invoices",
        alias = "profiles",
        alias = "webhooks"
    )]
    items: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct Links {
    next: Option<Link>,
}

#[derive(Debug, Deserialize)]
struct Link {
    href: String,
}

impl<T> Page<T> {
    /// Returns the items of the page.
    pub fn into_items(self) -> Vec<T> {
        self.embedded.items
    }

    /// Returns the id the next page starts from, if there is one.
    #[must_use]
    pub fn next_from(&self) -> Option<String> {
        let next = Url::parse(&self.links.next.as_ref()?.href).ok()?;
        next.query_pairs()
            .find(|(name, _)| name == "from")
            .map(|(_, from)| from.into_owned())
    }
}

/// A movement on a Mollie balance (Mollie OpenAPI, schema `entity-balance-transaction`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceTransaction {
    pub id: String,
    /// Such as `payment`, `refund`, `chargeback` or `outgoing-transfer`; Mollie adds types.
    #[serde(rename = "type")]
    pub kind: String,
    pub initial_amount: Amount,
    pub deductions: Option<Amount>,
    pub created_at: String,
    #[serde(default)]
    pub context: Context,
}

/// What a balance transaction is about; which fields are set depends on its type.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    pub payment_id: Option<String>,
    pub payment_description: Option<String>,
    pub refund_description: Option<String>,
    pub chargeback_description: Option<String>,
    pub settlement_id: Option<String>,
}

/// The fields of a payment the coding needs (Mollie OpenAPI, schema `entity-payment-response`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub id: String,
    pub profile_id: String,
    pub paid_at: Option<String>,
    pub created_at: String,
}

/// A payment link (Mollie OpenAPI, schema `payment-link-response`).
#[derive(Debug, Deserialize)]
pub struct PaymentLink {
    pub id: String,
}

/// The largest page Mollie gives (parameter `list-limit`).
const PAGE: &str = "250";

/// Reads a page of the transactions on the primary balance, newest first, from the id `from`.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operation `list-balance-transactions` (scope balances.read): the alias
// `primary` names the organisation's primary balance.
pub async fn balance_transactions(
    access: &Access,
    from: Option<&str>,
) -> Result<Page<BalanceTransaction>, MollieError> {
    json(
        page(access.api_with_testmode(), from).get("/balances/primary/transactions"),
        "balance transactions",
    )
    .await
}

/// Reads a payment.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
pub async fn payment(access: &Access, id: &str) -> Result<Payment, MollieError> {
    json(
        access
            .api_with_testmode()
            .get("/payments/{id}")
            .url_parameters([("id", id)]),
        "payment",
    )
    .await
}

/// A settlement: what Mollie paid out and, per calendar month, the revenue it counted
/// (Mollie OpenAPI, schema `entity-settlement-base`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settlement {
    pub id: String,
    /// The bank reference, as the transfer's line on the bank statement shows it.
    pub reference: Option<String>,
    pub amount: Amount,
    /// The months of the settlement, by year and by month.
    #[serde(default)]
    pub periods: BTreeMap<String, BTreeMap<String, Period>>,
}

/// One calendar month of a settlement.
#[derive(Debug, Default, Deserialize)]
pub struct Period {
    #[serde(default)]
    pub revenue: Vec<Subtotal>,
}

/// The revenue of one payment method in a period, at four decimals.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subtotal {
    pub amount_gross: Amount,
}

/// Reads a settlement.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operation `get-settlement` (scope settlements.read).
pub async fn settlement(access: &Access, id: &str) -> Result<Settlement, MollieError> {
    json(
        access.api().get("/settlements/{id}").url_parameters([("id", id)]),
        "settlement",
    )
    .await
}

/// Mollie's invoice of its costs for a month (Mollie OpenAPI, schema `entity-invoice`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invoice {
    pub id: String,
    /// The invoice number, such as `2024.10000`.
    pub reference: String,
    /// The invoice date, `YYYY-MM-DD`.
    pub issued_at: String,
    pub vat_amount: Amount,
    pub gross_amount: Amount,
}

/// Reads a page of the organisation's invoices, newest first, from the id `from`.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operation `list-invoices` (scope invoices.read); parameter `list-sort`
// defaults to newest first.
pub async fn invoices(access: &Access, from: Option<&str>) -> Result<Page<Invoice>, MollieError> {
    json(page(access.api(), from).get("/invoices"), "invoices").await
}

/// The opening of a balance report: what the balance held at the start of its first day.
#[derive(Debug, Deserialize)]
pub struct BalanceReport {
    totals: ReportTotals,
}

#[derive(Debug, Deserialize)]
struct ReportTotals {
    open: ReportSide,
    close: ReportSide,
}

#[derive(Debug, Deserialize)]
struct ReportSide {
    available: ReportAmount,
    pending: ReportAmount,
}

impl ReportSide {
    fn cents(&self) -> Result<i64, MollieError> {
        self.available
            .amount
            .cents()?
            .checked_add(self.pending.amount.cents()?)
            .ok_or(MollieError::Unreadable("balance report"))
    }
}

#[derive(Debug, Deserialize)]
struct ReportAmount {
    amount: Amount,
}

impl BalanceReport {
    /// Returns the available and the pending amount at the opening together, in cents.
    ///
    /// # Errors
    ///
    /// Returns [`MollieError::Unreadable`] for an amount that is not whole euro cents.
    pub fn opening_cents(&self) -> Result<i64, MollieError> {
        self.totals.open.cents()
    }

    /// Returns the available and the pending amount at the close together, in cents.
    ///
    /// # Errors
    ///
    /// Returns [`MollieError::Unreadable`] for an amount that is not whole euro cents.
    pub fn closing_cents(&self) -> Result<i64, MollieError> {
        self.totals.close.cents()
    }
}

/// A balance as it stands now (Mollie OpenAPI, schema `entity-balance`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    available_amount: Amount,
    pending_amount: Amount,
}

impl Balance {
    /// Returns the available and the pending amount together, in cents.
    ///
    /// # Errors
    ///
    /// Returns [`MollieError::Unreadable`] for an amount that is not whole euro cents.
    pub fn cents(&self) -> Result<i64, MollieError> {
        self.available_amount
            .cents()?
            .checked_add(self.pending_amount.cents()?)
            .ok_or(MollieError::Unreadable("balance"))
    }
}

/// Reads the primary balance as it stands now.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operation `get-primary-balance` (scope balances.read): `availableAmount`
// can be paid out, `pendingAmount` is still on its way; together they are what Mollie holds.
pub async fn primary_balance(access: &Access) -> Result<Balance, MollieError> {
    json(access.api().get("/balances/primary"), "balance").await
}

/// Reads the report of the primary balance for the day `on`, whose opening is the balance at the
/// end of the day before.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operation `get-balance-report` (scope balance-reports.read): `from` is
// inclusive and `until` exclusive, both in Europe/Amsterdam; `primary` names the primary balance.
pub async fn balance_report(access: &Access, on: Date) -> Result<BalanceReport, MollieError> {
    let until = on.tomorrow().map_err(|_| MollieError::Unreadable("balance report"))?;
    json(
        access.api_with_testmode().get("/balances/primary/report").query([
            ("from", on.to_string()),
            ("until", until.to_string()),
            ("grouping", "transaction-categories".to_owned()),
        ]),
        "balance report",
    )
    .await
}

/// A website profile of the organisation (Mollie OpenAPI, schema `entity-profile-response`).
#[derive(Debug, Deserialize, Serialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

/// Reads every website profile of the organisation.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operation `list-profiles` (scope profiles.read).
pub async fn profiles(access: &Access) -> Result<Vec<Profile>, MollieError> {
    let mut profiles = Vec::new();
    let mut from = None;
    loop {
        let page: Page<Profile> = json(page(access.api(), from.as_deref()).get("/profiles"), "profiles").await?;
        from = page.next_from();
        profiles.extend(page.into_items());
        if from.is_none() {
            return Ok(profiles);
        }
    }
}

/// Reads a page of the organisation's payment links.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operations `list-payment-links` and `get-payment-link-payments` (scope
// payment-links.read): a payment names no link, so a link's payments are read from the link.
pub async fn payment_links(access: &Access, from: Option<&str>) -> Result<Page<PaymentLink>, MollieError> {
    json(
        page(access.api_with_testmode(), from).get("/payment-links"),
        "payment links",
    )
    .await
}

/// Reads a page of the payments made through the payment link `link`, newest first.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
pub async fn link_payments(access: &Access, link: &str, from: Option<&str>) -> Result<Page<Payment>, MollieError> {
    json(
        page(access.api_with_testmode(), from)
            .get("/payment-links/{link}/payments")
            .url_parameters([("link", link)]),
        "payment link payments",
    )
    .await
}

/// The events whose webhook starts the pull sooner.
// NOTE: Mollie docs `reference/webhooks-new.md`, "Global Events": `payment.paid` (payments.read)
// and `balance-transaction.created` (balances.read); the refund and chargeback events are beta.
pub const WEBHOOK_EVENTS: [&str; 2] = ["payment.paid", "balance-transaction.created"];

/// A webhook subscription (Mollie OpenAPI, schemas `create-webhook` and `list-entity-webhook`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Webhook {
    pub id: String,
    pub url: String,
    /// The signing secret; Mollie gives it only in the answer to the creation.
    pub webhook_secret: Option<String>,
}

/// Subscribes `url` to [`WEBHOOK_EVENTS`] and returns the subscription with its signing secret.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer, and
/// [`MollieError::Unreadable`] for an answer without a signing secret.
// NOTE: Mollie OpenAPI, operation `create-webhook` (scope webhooks.write): `testmode` goes in the
// body for an organisation-level token (schema `oauth-testmode-create`).
pub async fn create_webhook(access: &Access, url: &str) -> Result<Webhook, MollieError> {
    let webhook: Webhook = json(
        access.api().post("/webhooks").json(serde_json::json!({
            "name": "OpenCash",
            "url": url,
            "eventTypes": WEBHOOK_EVENTS,
            "testmode": access.testmode,
        })),
        "webhook",
    )
    .await?;
    if webhook.webhook_secret.as_deref().is_none_or(str::is_empty) {
        return Err(MollieError::Unreadable("webhook secret"));
    }

    Ok(webhook)
}

/// Reads the organisation's webhook subscriptions; an organisation holds at most three.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie OpenAPI, operation `list-webhooks` (scope webhooks.read); Mollie docs
// `reference/webhooks-new.md`, "Limits": three active subscriptions in live mode, two in test mode.
pub async fn webhooks(access: &Access) -> Result<Vec<Webhook>, MollieError> {
    let page: Page<Webhook> = json(page(access.api(), None).get("/webhooks"), "webhooks").await?;

    Ok(page.into_items())
}

/// Removes the webhook subscription `id`; one Mollie no longer knows is gone all the same.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses otherwise or does not answer.
// NOTE: Mollie OpenAPI, operation `delete-webhook` (scope webhooks.write): `204`, a `404` for an
// unknown id and a `422` for one deleted already.
pub async fn delete_webhook(access: &Access, id: &str) -> Result<(), MollieError> {
    let request = access
        .api()
        .delete("/webhooks/{id}")
        .url_parameters([("id", id)])
        .json(serde_json::json!({ "testmode": access.testmode }));
    match send(request).await {
        Ok(_) | Err(MollieError::Refused(404 | 422)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Says whether one of the `X-Mollie-Signature` headers signs `body` with `secret`.
// NOTE: Mollie docs `reference/webhooks-new.md`, "Manual signature verification": `sha256=` and
// the hex HMAC-SHA256 of the unaltered body; during a secret rotation more than one header comes.
pub fn signed<'a>(secret: &[u8], body: &[u8], signatures: impl IntoIterator<Item = &'a str>) -> bool {
    use std::fmt::Write as _;

    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, secret);
    let tag = aws_lc_rs::hmac::sign(&key, body);
    let expected = tag.as_ref().iter().fold(String::with_capacity(64), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    signatures.into_iter().any(|header| {
        header.strip_prefix("sha256=").is_some_and(|given| {
            aws_lc_rs::constant_time::verify_slices_are_equal(
                given.to_ascii_lowercase().as_bytes(),
                expected.as_bytes(),
            )
            .is_ok()
        })
    })
}

fn page(api: PendingRequest, from: Option<&str>) -> PendingRequest {
    let api = api.query([("limit", PAGE)]);
    match from {
        Some(from) => api.query([("from", from)]),
        None => api,
    }
}

/// Returns the URL that sends the penningmeester to Mollie to grant OpenCash access.
///
/// # Errors
///
/// Returns the URL parser's error, which the constant endpoint never gives.
// NOTE: Mollie docs "Onboard merchants", step 2: `client_id`, `redirect_uri`, `response_type`,
// `scope` and a random `state` against CSRF (RFC 6749 section 10.12).
pub fn authorization_url(app: App<'_>, redirect_uri: &str, state: &str) -> Result<String, url::ParseError> {
    let mut url = Url::parse(AUTHORIZE)?;
    url.query_pairs_mut()
        .append_pair("client_id", app.client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPES)
        .append_pair("state", state)
        .append_pair("approval_prompt", "auto");

    Ok(url.into())
}

/// Exchanges the authorization code for the tokens.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses the code or does not answer.
// NOTE: Mollie docs "Generate tokens": client credentials by Basic authentication; the code lives
// 30 seconds ("Onboard merchants", step 3).
pub async fn exchange(app: App<'_>, redirect_uri: &str, code: &str) -> Result<Tokens, MollieError> {
    let request = API
        .request()
        .post(TOKENS)
        .basic_auth(app.client_id, app.client_secret)
        .form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
        ]);

    json(request, "token response").await
}

/// Exchanges the refresh token for a fresh access token.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses the token or does not answer.
pub async fn refresh(app: App<'_>, refresh_token: &str) -> Result<Tokens, MollieError> {
    let request = API
        .request()
        .post(TOKENS)
        .basic_auth(app.client_id, app.client_secret)
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh_token)]);

    json(request, "token response").await
}

/// Revokes the refresh token, which ends the authorization of OpenCash at Mollie.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
// NOTE: Mollie docs "Revoke tokens": `DELETE /oauth2/tokens` answers 204.
pub async fn revoke(app: App<'_>, refresh_token: &str) -> Result<(), MollieError> {
    let request = API
        .request()
        .delete(TOKENS)
        .basic_auth(app.client_id, app.client_secret)
        .form([("token_type_hint", "refresh_token"), ("token", refresh_token)]);
    send(request).await?;

    Ok(())
}

/// Reads the organisation of the access.
///
/// # Errors
///
/// Returns a [`MollieError`] when Mollie refuses or does not answer.
pub async fn organization(access: &Access) -> Result<Organization, MollieError> {
    json(access.api().get("/organizations/me"), "organization").await
}

impl From<Unanswered> for MollieError {
    fn from(error: Unanswered) -> Self {
        match error {
            Unanswered::Unreachable(error) => Self::Unreachable(error),
            Unanswered::TooLarge(_) => Self::Unreadable("size"),
            Unanswered::Slow(_) => Self::Unreadable("answer in time"),
        }
    }
}

/// Sends a request and returns its successful answer, read within the caps of the API.
///
/// # Errors
///
/// Returns [`MollieError::Unreachable`] without an answer, [`MollieError::Unreadable`] for one
/// past a cap and [`MollieError::Refused`] for an error status.
pub async fn send(request: PendingRequest) -> Result<Answer, MollieError> {
    let response = API.send::<MollieError>(request).await?;
    if response.successful() {
        Ok(response)
    } else {
        Err(MollieError::Refused(response.status.as_u16()))
    }
}

/// Sends a request and reads its JSON answer as `T`.
///
/// # Errors
///
/// Returns the errors of [`send`] and [`MollieError::Unreadable`] naming `what`.
pub async fn json<T: DeserializeOwned>(request: PendingRequest, what: &'static str) -> Result<T, MollieError> {
    send(request).await?.json().map_err(|_| MollieError::Unreadable(what))
}
