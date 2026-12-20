<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Ponto Connect for OpenCash: integration design

Date: 2026-12-16. Owner decision of the same day: verenigingen connect bank accounts through Ponto (Isabel Group), each vereniging pays Ponto itself, OpenCash pays nothing for the bank link. Every claim carries its source. Pages were read rendered (the documentation sites are single-page apps) with a neutral client; no dashboard was signed in to.

Short names for the sources used most:

| Short | URL |
|---|---|
| PC-Services | <https://documentation.isabel.eu/ponto-connect/2/products> (Ponto Connect v2 services, workflows, integrations, billing) |
| PC-API | <https://documentation.isabel.eu/ponto-connect/2/api/curl> (Ponto Connect v2 API reference) |
| PC-GS | <https://documentation.isabel.eu/ponto-connect/2/getting-started> |
| PC-GoLive | <https://documentation.isabel.eu/ponto-connect/2/go-live> |
| PC-FAQ | <https://documentation.isabel.eu/ponto-connect/faq> |
| Hub-GS | <https://documentation.isabel.eu/getting-started> |
| Hub-GoLive | <https://documentation.isabel.eu/go-live> |
| Hub-Security | <https://documentation.isabel.eu/security> |
| Hub-Webhooks | <https://documentation.isabel.eu/webhooks> |
| Ponto-Connect | <https://documentation.myponto.com/developers/connect-integrations> |
| Ponto-Custom | <https://documentation.myponto.com/developers/custom-integrations> |
| Ponto-Terms | <https://documentation.myponto.com/en/terms-and-conditions/v5.0> (effective 1 September 2024) |
| Price-Customer | <https://myponto.com/en/pricing/customer-paying-model/> |
| Price-Partner | <https://myponto.com/en/pricing/partner-paying-model/> |

`documentation.ibanity.com/ponto-connect/...` (the link on Ponto-Connect) now redirects to `documentation.isabel.eu`, where only the versioned paths above answer; the unversioned ones return 404.

## 0. Finding first: the sandbox the stichting made is probably the wrong product

Ponto offers two kinds of integration. A **custom integration** is made in the Ponto dashboard of one organisation, uses the client-credentials grant on `api.myponto.com`, and is for "bespoke software hosted on the organization's premises ... (No multi-tenant here)" (<https://documentation.myponto.com/developers/integrations-in-a-nutshell>, Ponto-Custom). A multi-tenant service "must become partners of Ponto and use Ponto Connect" (Ponto-Connect). Ponto Connect runs on the Isabel API Hub: a developer account at <https://developer.isabel.eu>, an application with the Ponto Connect product, a client TLS certificate, and the API at `https://api.ibanity.com/ponto-connect/` (Hub-GS, PC-GS, PC-API "Authentication").

"A Ponto account with a sandbox integration" sounds like the first kind. It is still useful: the stichting's Ponto organisation, switched to sandbox, holds the fake bank accounts a tester links (digipass answer always `123456`; PC-Services "Sandbox"). But OpenCash needs a sandbox **application** in the Isabel developer portal with Ponto Connect activated (section 5).

## 1. The flow for a vereniging

### 1.1 Who creates the Ponto account

The penningmeester starts in OpenCash and is redirected to Ponto's authorization URL. A vereniging without a Ponto account creates one inside that flow: Ponto's optional onboarding-details call exists so that "if your customer does not have a Ponto account yet ... Ponto will pre-fill the onboarding forms with the data you sent upfront" (PC-Services, "Access Authorization", step 1; `POST /ponto-connect/onboarding-details`, PC-API "Onboarding Details"). The user-info endpoint reports `onboardingComplete` (PC-API "User Info"). So the vereniging does not need to sign up at Ponto first, though it may.

One Ponto organisation per vereniging. Tokens "are linked to organizations in Ponto, not to customers" and "one and only one refresh token is valid for your app (Oauth2 client) per organization" (PC-Services, "Token Basics"). Moneybird tells its users the same in practice: "You can't use one Ponto account for multiple administrations" (paraphrased; <https://www.moneybird.nl/helpcenter/nl/articles/208068-bankkoppeling-via-ponto>).

OpenCash does not send onboarding details. It would send the penningmeester's name and e-mail to Ponto before the person chose to go there; the step is optional and the saving is a few form fields (`least-code.md`, AVG data minimisation).

### 1.2 Terms, payment, price

- **Terms.** The vereniging accepts Ponto's Service Terms and Conditions when it registers; the person registering warrants "that you have all mandates necessary to bind Customer" (Ponto-Terms, preamble). Consent under PSD2 is asked "through the Customer" by an "I agree" style action (Ponto-Terms, "PSU Consent"). OpenCash is the "Partner" in those terms (Ponto-Terms, definitions).
- **Who pays.** Two models: in the Customer Paying Model "the end users themselves register directly with Ponto and we charge them based on usage" (<https://myponto.com/en/pricing>); "Your end customer is billed directly by Ponto" (Price-Partner). The partner picks the model when it activates Ponto Connect ("the paying model you selected when you activated your Ponto Connect product"; PC-Services, "Billing"). The owner's decision means OpenCash activates the **Customer Paying Model**.
- **How billed.** "Isabel will invoice the charges for the Service to Customer monthly in arrears"; invoices are paid "by using one of the payment means available on the Service's portal"; due "within ten (10) days"; "All prices, fees and rates are specified in euro (EUR), VAT excluded", indexed on the Agoria wage index; a rate change is announced "at least three (3) months in advance" (Ponto-Terms, "Service charges and payment", "Payment Terms"). Billing counts "the number of bank accounts that the customer has linked to this integration during the month", pro rata (PC-Services, "Billing of the Account Information Service"). Banks marked "experimental" are free (same section).
- **Price.** Ponto's own pages publish no amount. They say "a simple monthly subscription per linked account", "Free 14-day trial period", "Automatic discount when linking more than 10 accounts" (Price-Customer), and "Isabel will inform Customer of the Service rates ... through a posting on the pricing page under the myponto.com internet domain or by email" (Ponto-Terms). The posting was not on the pricing pages on 2026-12-16 (Price-Customer, Price-Partner, <https://myponto.com/en/pricing>, all checked for amounts). Only third parties give a figure: EUR 4 per month (<https://www.informer.nl/koppelingen/banken/ponto>; Odoo 13 docs, <https://www.odoo.com/documentation/user/13.0/nl/accounting/bank/feeds/ponto.html>), both older and not confirmed by Ponto. Ponto's support knowledge base (`pontosupport.isabel.eu`) answered "temporarily unavailable" on 2026-12-16. **Open: the current end-user price, from Ponto sales or the dashboard at signup.**
- **Watch-out.** Ponto bills an integration until it is revoked, even when the refresh token has expired: "if your refresh token is expired, we still consider the related integration as active" (PC-Services, "Billing"). OpenCash must revoke the integration when a vereniging disconnects or leaves, or the vereniging keeps paying (section 3.8).
- **Capacity clause.** Ponto makes the service available "only ... to PSUs that make use of the Service for the sole purposes of their trade, business or profession" (Ponto-Terms, "Customer Capacity"). A vereniging is not a consumer, so this likely fits; it is a legal reading for the owner, not settled here.

### 1.3 Linking and authorizing bank accounts

Two separate authorizations exist, and the design must keep them apart:

1. **The bank's consent to Ponto, per bank account.** The vereniging links its bank account in Ponto and authenticates at the bank (PC-Services, "Setting the scene", step A). Each Ponto account carries `authorizedAt` and `authorizationExpirationExpectedAt` (PC-API "Account attributes"). The EU cap is 180 days (Commission Delegated Regulation (EU) 2022/2360, amending RTS art. 10 and adding art. 10a; <https://eur-lex.europa.eu/eli/reg_del/2022/2360/oj>); Moneybird: "Door regelgeving mag Ponto de koppeling met je bankrekening maximaal 180 dagen in stand houden", and a bank may set a shorter period (<https://www.moneybird.nl/helpcenter/nl/articles/208078-koppeling-met-ponto-verlopen-vernieuwen-of-stopzetten>). OpenCash reads the date from Ponto and never assumes 90 or 180.
2. **The vereniging's consent to OpenCash, per Ponto organisation.** The OAuth flow below. The penningmeester selects which bank accounts OpenCash may read and can change that later in Ponto "without having to undergo a new access authorization flow" (PC-Services, "Access Authorization"). OpenCash learns of changes through the `integration.accountAdded` and `integration.accountRevoked` webhooks or by listing accounts (PC-Services, "Bank Accounts").

**Reauthorization of a bank account** (the 180-day renewal) can start from OpenCash: `POST /ponto-connect/accounts/{id}/reauthorization-requests` with a `redirectUri` returns `links.redirect`, a Ponto URL; after the bank flow Ponto sends the user back to the `redirectUri`, and the `account.reauthorized` webhook fires. One account per request, but the user may renew several at the bank in one go, so OpenCash re-reads `authorizedAt` and `authorizationExpirationExpectedAt` of every account afterwards (PC-Services, "Account Reauthorization"; PC-API "Reauthorization Request"). A representative (someone acting for another organisation through a Ponto mandate) cannot do this (same section).

## 2. The technical integration

### 2.1 OAuth 2

- **Grant.** "We use the Oauth 2 authorization code flow with the PKCE extension for the initial authorization. Subsequently, you should use the refresh token flow" (PC-Services, "Access Authorization").
- **Authorization URL.** Sandbox `https://sandbox-authorization.myponto.com/oauth2/auth`, live `https://authorization.myponto.com/oauth2/auth`, with `client_id`, `redirect_uri` (whitelisted in the developer portal), `response_type=code`, `scope`, `state`, `code_challenge`, `code_challenge_method=S256` ("should always be"), optional `onboarding_details_id`, optional `language` (`en`, `fr`, `nl`, `es`) (PC-Services, step 2).
- **Scopes.** `ai` for account information, `pi` for payments, `name` for the organisation's name at user info, `offline_access` for a refresh token (same step). OpenCash asks `ai name offline_access`; never `pi`, since OpenCash initiates no payments. The token's scope "will always contain offline_access and ai" (PC-API "Token Object").
- **Token endpoint.** `POST https://api.ibanity.com/ponto-connect/oauth2/token`, form-encoded, HTTP Basic `client_id:client_secret`, over mTLS. Initial: `grant_type=authorization_code`, `code`, `client_id`, `redirect_uri`, `code_verifier`. Refresh: `grant_type=refresh_token`, `refresh_token`, `client_id`. Client token for the usage and integration endpoints: `grant_type=client_credentials` (PC-API "Request Initial Tokens", "Request Access Token", "Request Client Access Token").
- **Lifetimes.** Access token 30 minutes (`expires_in: 1800`). The refresh token is single use: "Once used, it is immediately invalidated and you receive a new refresh token in exchange"; it "expires after 90 days if you do not use it"; refreshing works "indefinitely" before that (PC-Services, "Token Basics", "Access Authorization" step 4). Ponto warns of races: use a distributed mutex around the refresh, and "make sure that the refresh token is renewed outside of the main database transaction. Otherwise, a bug in your code parsing the account information might rollback the DB transaction and forget the new refresh token" (PC-Services, "Token Basics").
- **Revocation.** `POST /ponto-connect/oauth2/revoke` with `token` (needs an unexpired refresh token), or, with a client access token and the organisation id, `DELETE /ponto-connect/organizations/{organizationId}/integration`, which works "even if your refresh token is lost or expired" (PC-API "Revoke Refresh Token", "Integration"; PC-FAQ "How can I revoke an integration if my refresh token is expired?"). Ponto advises recording the organisation id (user info `sub`) right after authorization (PC-Services, "Recording Relevant Information").

### 2.2 mTLS and request signing

- **TLS client certificate, always.** "You must always secure the communication in the transport layer by using TLS with mutual authentication"; "Requests without a valid client TLS certificate will also be rejected" (Hub-Security). The certificate also decides sandbox or live: "your client certificate will determine which mode you are in" (PC-API "Introduction").
- **Sandbox.** The portal generates the private key and certificate; you download both and set a passphrase (Hub-Security; Hub-GS).
- **Live.** "You must generate the private key on your own infrastructure and then generate a certificate signing request (CSR)"; the portal returns the certificate. Self-generated certificates last one year; Isabel mails all team members 61, 30, 7 and 1 day before expiry; several certificates may be valid at once for a smooth rollover (Hub-Security, "Certificates Expiration & Revocation"). Behind an outgoing proxy, the certificate sits on the proxy (Hub-Security).
- **HTTP signatures (hs2019, RSASSA-PSS SHA-256).** The sources disagree on whether account-information calls need them in live. The Ponto Connect API reference says "payment HTTP requests for live applications must be signed" (PC-API "Signature"), and the Ponto Connect go-live guide says the signature certificate is needed "only if you want to create (bulk) payments" (PC-GoLive). The Hub pages say signing is "required for live applications for XS2A, Isabel Connect & Ponto Connect" (Hub-GS) and "we request that XS2A, Isabel Connect, and Ponto Connect customers sign their HTTP requests for live applications" (Hub-Security). The product pages are the more specific source, and OpenCash makes no payments, so **OpenCash does not sign requests**; the question goes to Isabel at go-live activation (section 5.2). Not signing also matters for post-quantum (section 4).

### 2.3 Endpoints (all under `https://api.ibanity.com/ponto-connect`, JSON:API, `Accept: application/vnd.api+json`, `Authorization: Bearer`; PC-API)

| Purpose | Endpoint |
|---|---|
| User info (organisation id `sub`, `name`, `onboardingComplete`) | `GET /userinfo` (PC-API "Get User Info") |
| Accounts in the integration's scope | `GET /accounts`, `GET /accounts/{id}` |
| Remove an account from the integration (stops its billing) | `DELETE /accounts/{id}` (PC-API "Revoke Account") |
| Booked transactions | `GET /accounts/{accountId}/transactions`, `GET /accounts/{accountId}/transactions/{id}` |
| Transactions changed by one synchronization | `GET /synchronizations/{synchronizationId}/updated-transactions` |
| Pending transactions | `GET /accounts/{accountId}/pending-transactions` and `/synchronizations/{id}/updated-pending-transactions` |
| Create and read a synchronization | `POST /synchronizations` (`resourceType: account`, `resourceId`, `subtype` one of `accountDetails`, `accountTransactions`, `accountTransactionsWithUnsettled`, `customerIpAddress` mandatory), `GET /synchronizations/{id}` |
| Reauthorization request | `POST /accounts/{accountId}/reauthorization-requests` |
| Usage per organisation and month | `GET /organizations/{organizationId}/usage/{month}` (PC-API "Usage"; client token) |
| Delete the integration | `DELETE /organizations/{organizationId}/integration` (client token) |
| Webhook signing keys | `GET https://api.ibanity.com/webhooks/keys` over mTLS (Hub-Webhooks, "Key Rotation") |

**Synchronizations.** Ponto syncs by itself when the customer links or reauthorizes an account, uses the Ponto dashboard, and "Four times a day in the background (every six hours starting at 2 a.m., 8 a.m., 2 p.m., 8 p.m.)" (PC-Services, "Synchronization of account information in Ponto"; the time zone is not stated). In v2 "you are not allowed to create account information synchronizations in the background anymore" (PC-Services, "Version 2 Migration Guide"). A synchronization OpenCash creates needs the customer present and their "genuine IP address"; faking it "is considered as an infringement of our Special Terms and Conditions" and may block the application (PC-Services, same section; Ponto-Terms, "Bank Account Data Synchronizations": at most four unattended requests per 24 hours per account, all done by Isabel). Limits: "a maximum of 50 synchronizations per day per account", 5 minutes between attended ones (PC-Services, migration guide), while PC-API "Synchronization" still says 30 minutes. OpenCash treats a refusal as "try later" and shows the time of the last sync.

### 2.4 Pagination, rate limits, idempotency

- **Pagination:** cursors `page[limit]` (1 to 100, default 10), `page[before]`, `page[after]`; responses carry `links.first`, `prev`, `next` and `meta.paging` (PC-API "Pagination", "List Transactions"). The sort order of a transaction list is not documented. **Open: confirm in the sandbox that the list is newest first** before the fetch stops early on known ids (section 3.3).
- **Rate limits:** none documented for reads in PC-API (searched "rate", "429", "too many"); only the synchronization limits above.
- **Idempotency:** optional `Ibanity-Idempotency-Key` (UUID v4) on POST and PATCH (PC-API "Idempotency"). OpenCash sends one on `POST /synchronizations` and on reauthorization requests.
- **Request id:** every response has an `ibanity-request-id` header for support (PC-API "Request ID"); OpenCash logs it with the error, never the body.

### 2.5 Webhooks

- **Setup:** URL and event subscriptions in the "Webhooks tab of the Developer Portal application page", for sandbox and live (Hub-Webhooks). Ponto Connect events are configured "via your developer portal" (PC-Services, "Webhooks").
- **Delivery:** unauthenticated POST, answer 200 within 5 seconds or Isabel retries; order is not guaranteed; long work goes after the 200; payloads carry ids only ("we avoid providing sensitive information in the event payloads"); after days of failures Isabel e-mails and later disables the webhook; logs and manual retries in the portal (Hub-Webhooks, "Handling webhooks").
- **Source IPs:** 52.58.59.187, 18.197.178.200, 18.184.237.84, 18.158.33.13 (Hub-Webhooks, "IP Allow List"); optional filter, never a substitute for the signature.
- **Signature:** a JWT in the `Signature` header, `alg` always RS512 ("You should hardcode it ... to avoid signature downgrade attacks"); `kid` selects a key from `/webhooks/keys` (fetched with the application certificate; sandbox and live keys differ; cache at most 1 hour; a new key appears at least 2 hours before use). Claims: `aud` = the application's id, `iss` = `https://api.ibanity.com`, `digest` = Base64 SHA-512 of the raw body, `exp`, `iat`, and `jti` "to prevent a webhook from being replayed" (Hub-Webhooks, "Signature", "Key Rotation"). Isabel's Ruby client checks the same, with a 30-second tolerance (<https://github.com/ibanity/ibanity-ruby/blob/master/lib/ibanity/webhook.rb>).
- **Events (Ponto Connect, type prefix `pontoConnect.`):** `synchronization.succeededWithoutChange`, `synchronization.failed`, `account.detailsUpdated`, `account.transactionsCreated` (with `count`), `account.transactionsUpdated`, `account.pendingTransactionsCreated`, `account.pendingTransactionsUpdated`, `account.reauthorized`, `organization.blocked`, `organization.unblocked`, `integration.accountAdded`, `integration.accountRevoked`, `integration.created`, `integration.revoked`, `paymentRequest.closed` (PC-API "Webhook Resources"). Payload shape, for example `account.transactionsCreated`: `{"type": "pontoConnect.account.transactionsCreated", "id": <event id>, "attributes": {"createdAt", "count"}, "relationships": {"account", "organization", "synchronization"}}` (same).

### 2.6 Transaction fields (PC-API "Transaction attributes")

| OpenCash needs | Ponto field | Note |
|---|---|---|
| Stable id | `id` (UUID) | The resource id. `digest` is no id: it "may NOT be unique if the exact same transaction happens on the same day, on the same account". |
| Amount | `amount` (number, signed), `currency` | A JSON number: parse from the raw text as an exact decimal, never through `f64` (`reliability.md`). Refuse a non-EUR line with a clear message. |
| Counterparty IBAN | `counterpartReference` | "Number representing the counterpart's account"; not always an IBAN. |
| Counterparty name | `counterpartName` | Typed "object" in the reference, a string or null in the example. Treat as optional text. |
| Remittance info | `remittanceInformation`, `remittanceInformationType` (`structured` or `unstructured`) | Plus `description` and `additionalInformation`. |
| Booking date | `executionDate` | "the moment when the financial institution recorded" it. |
| Value date | `valueDate` | |
| Bank's own reference | `internalReference` | "Internal resource reference given by the financial institution". |
| SEPA ids | `endToEndId`, `mandateId`, `creditorId`, `bankTransactionCode` (ISO 20022), `proprietaryBankTransactionCode`, `purposeCode` | `mandateId` and `creditorId` match a Congressus direct-debit batch line. |
| Changed? | `updatedAt` | "When this transaction was last synchronized successfully". |

Account fields: `reference` with `referenceType` (`IBAN`, `BBAN`, ...), `holderName`, `currency` (multi-currency accounts share an IBAN; PC-Services "Multi-currency accounts"), `currentBalance` with `currentBalanceReferenceDate`, `authorizationExpirationExpectedAt`, `deprecated`, and `meta.availability` (`readonly` during bank maintenance) and `meta.latestSynchronization` with its `errors` (PC-API "Account").

Pending transactions "are provided only for information purposes. You shall not consider them in your bookkeeping"; a pending line becomes a booked one "with a different identifier" and cannot be linked to it (PC-Services, "Remark about pending transactions"). OpenCash ignores them.

### 2.7 Error states

- **Bank consent expired or invalid:** the synchronization `errors` array holds `authorizationExpired` ("ask the user to reauthorize the account on their Ponto dashboard"), `authorizationInvalid`, `authorizationRevoked` ("revoked by the user"), or `technicalFailure` (temporary) (PC-API "Synchronization", possible errors). It arrives through the `synchronization.failed` webhook and in `meta.latestSynchronization` of the account.
- **Integration revoked by the vereniging:** Ponto "immediately invalidate[s] your refresh token"; "you will receive an error message the next time" (PC-Services, "Disabled Integrations"); the `integration.revoked` webhook fires (PC-API). The exact OAuth error body is not documented; RFC 6749 section 5.2 says a refresh with a revoked or expired grant returns `invalid_grant`. **Open: confirm the body in the sandbox by revoking the integration in the Ponto dashboard.**
- **Refresh token expired (90 days unused):** the same token error; the penningmeester redoes the OAuth flow; the bank accounts stay in scope (PC-Services, "Disabled Integrations").
- **Organisation blocked by Ponto** (for example unpaid invoices): "an explicit error code in the response" and `organization.blocked` (same section).
- **Account deprecated:** readable, but no new syncs once its authorization expires; the user must authorize the replacement bank (PC-API "Account attributes", `deprecated`).

## 3. How it fits OpenCash

### 3.1 Storage and encryption

- **Per vereniging, encrypted under the vereniging's data key** (`docs/ARCHITECTURE.md` 4.1; `.claude/rules/tenant-isolation-and-encryption.md`): the Ponto refresh token. Column-bound associated data as for every encrypted field.
- **Per vereniging, readable:** the Ponto organisation id (`sub`), the Ponto account ids, `authorizationExpirationExpectedAt`, the last-sync time and state. They are ids, dates and states, the class 4.1 keeps readable. The organisation id must be readable without a session: the webhook names the organisation, and the exit flow revokes by organisation id even when the token is gone. Its lookup to a vereniging uses the same RLS-safe path as Mollie Connect's webhook (5.1).
- **Platform secrets, outside the database:** client id, client secret, application id (the webhook `aud`), the TLS client certificate and its private key and passphrase. They come from the environment like the other integration settings; the server refuses to start without them when Ponto is enabled (`reliability.md`, fail loud). The live private key is generated on OpenCash's own server (Hub-Security) and never enters the repository.
- **Access tokens are never stored.** Each job run refreshes once and keeps the 30-minute access token in memory.

### 3.2 Refreshing the token safely

One refresh token per organisation, single use (2.1). Per vereniging: take a row lock on the Ponto connection row (`SELECT ... FOR UPDATE`) in a short transaction, call the token endpoint, write the new encrypted refresh token, commit; then fetch and import in a second transaction. This follows Ponto's advice to renew outside the main transaction (PC-Services, "Token Basics"). If the process dies between Ponto's answer and the commit, the token is lost and the penningmeester reconnects; the window is one HTTP round trip. A token error marks the connection `disconnected` (3.6). OpenCash uses each token several times a day, so the 90-day idle expiry only hits a connection that is already broken.

### 3.3 Background sync with no one signed in

OpenCash never creates a synchronization in the background (2.3). It reads what Ponto synced:

1. **Webhook-driven:** `account.transactionsCreated` and `account.transactionsUpdated` queue a fetch job for that account (3.4).
2. **Scheduled fallback:** a job four times a day, about an hour after Ponto's runs (PC-Services, "Fetching account information": "call the API one or two hours after Ponto's background synchronization moments"), fetches each connected account. It covers a lost or late webhook. The time zone of Ponto's 2/8/14/20 h is not stated; the schedule uses Europe/Brussels and the fallback is harmless if off.
3. **Fetch:** list the account's transactions newest first and page until a whole page holds only known Ponto ids, then stop (needs the sort order confirmed, 2.4). For `transactionsUpdated`, read `/synchronizations/{id}/updated-transactions`. Also refresh the account (balance, `authorizationExpirationExpectedAt`, `latestSynchronization.errors`).
4. **"Nu verversen" (penningmeester present):** a button on the bank account page creates a `accountTransactions` synchronization with the penningmeester's real client IP and an idempotency key; the resulting webhook triggers the fetch. A refusal (too soon, limit reached) shows the last sync time. The IP comes from the request as the framework sees it behind OpenCash's own proxy; it is sent to Ponto and stored nowhere.

A job carries only the vereniging id and the Ponto account id, never decrypted data (`tenant-isolation-and-encryption.md`). Each run is one transaction per account, so a retry books nothing twice (`reliability.md`).

### 3.4 The webhook only triggers a fetch

`POST /webhooks/ponto`, outside the session middleware and without CSRF:

1. Read the raw body; refuse above a small size limit.
2. Verify the `Signature` JWT: alg fixed to RS512; key by `kid` from `/webhooks/keys` (cached up to 1 hour, refetched once on an unknown `kid`); `aud` equals the configured application id; `iss` equals `https://api.ibanity.com`; `exp` and `iat` within a 30-second tolerance; `digest` equals Base64 SHA-512 of the raw body (Hub-Webhooks).
3. Refuse a replayed `jti` (a table with a unique `jti` and an expiry, pruned by the scheduler).
4. Map `relationships.organization.data.id` to a vereniging; unknown organisation: 200 and nothing else (Isabel would otherwise retry for days).
5. Queue a job with the vereniging id, the event type and the account or synchronization id; answer 200. The job fetches from the API; nothing in the body is booked (`reliability.md`: "A webhook body is never trusted").

`integration.revoked`, `integration.accountRevoked`, `organization.blocked` and `synchronization.failed` also only queue a job that reads the state from the API (or, for a revoked integration, finds the token refused) and updates the connection state.

### 3.5 Dedup and matching with camt.053 uploads

- **One Ponto line, one bank line:** a unique index on `(vereniging_id, ponto_transaction_id)` where the source is Ponto. The import upserts: a new id inserts; a known id with a newer `updatedAt` updates the line while it is unprocessed. A line already processed in Te verwerken is never changed (posted entries are immutable); the line gets a warning "De bank heeft deze regel gewijzigd na verwerking" with the old and new values, and the penningmeester corrects with a new entry if needed (`people-decide-opencash-reminds.md`).
- **Ponto and uploads on the same account.** Moneybird's answer is to let the user choose the period: "Kies alleen de periode die je mist, zo voorkom je dubbele transacties" (<https://www.moneybird.nl/helpcenter/nl/articles/208068-bankkoppeling-via-ponto>). OpenCash does the same with a fixed rule, no heuristics: when the penningmeester links a Ponto account to an OpenCash bank account, OpenCash sets a **start date** (default: the day after the last uploaded statement of that account; the penningmeester may move it). Ponto lines before the start date are not imported. An upload for that account imports only lines before the start date; its lines on or after it are listed as "Al via Ponto" and skipped, and its closing balance is still checked against the ledger. This keeps the line key of #21 unchanged and needs no cross-source matching.
- **Why not match line by line.** Ponto exposes `internalReference` (the bank's reference) and `endToEndId`. Whether `internalReference` equals the camt.053 `AcctSvcrRef` of the same bank is not documented by Ponto, and the sandbox has only fake banks (PC-Services, "Sandbox"). OpenCash stores `internalReference` in the line's bank-reference field, so a later comparison against a real upload can show whether the two agree; until then the start date decides.

### 3.6 Te verwerken

Ponto lines enter the same "Te verwerken" list as uploaded lines (`docs/ARCHITECTURE.md` section 6), with the same proposals (open invoice, Congressus invoice or direct-debit batch via `mandateId` and `creditorId`, Mollie settlement, earlier similar line). Only the penningmeester processes them (`bank-manual-upload-first.md`). The screen shows the bank balance from Ponto's `currentBalance` at `currentBalanceReferenceDate`, so the difference check works without a statement. Each line shows its source (upload or Ponto).

### 3.7 What the penningmeester sees when an authorization ends

| State | Source | What OpenCash shows | Action |
|---|---|---|---|
| Bank consent ends within 14 days | `authorizationExpirationExpectedAt` | Banner on the bank account and Te verwerken pages: "De toestemming voor <bank> ••1234 loopt af op <datum>". Mail to the penningmeester at 14, 7 and 1 days and on the day | "Vernieuwen" starts a reauthorization request and redirects to Ponto; back on `/bank/ponto/callback`, OpenCash re-reads all accounts |
| Bank consent ended | sync error `authorizationExpired` or `authorizationInvalid` | Red banner: "Geen nieuwe transacties sinds <laatste sync>"; the account is marked stale | Same "Vernieuwen" |
| Integration revoked or token expired | token error, `integration.revoked` | "De koppeling met Ponto is verbroken" | "Opnieuw koppelen" starts the OAuth flow; the start dates stay |
| Account removed from the integration | `integration.accountRevoked` | The bank account shows "Niet meer via Ponto"; uploads accepted again from the day after the last Ponto line | Add it again in Ponto, or upload |
| Organisation blocked | `organization.blocked`, explicit error | "Ponto heeft jullie organisatie geblokkeerd; neem contact op met Ponto" | Contact Ponto (often an unpaid invoice) |
| Bank maintenance | `meta.availability: readonly`, `technicalFailure` | "Ponto kan <bank> nu niet bereiken" with the last sync time; never an empty list or a zero balance | None |

Moneybird warns 7 days ahead in the app and mails the owner 16, 7 and 1 days ahead and on the day (<https://www.moneybird.nl/helpcenter/nl/articles/208078-koppeling-met-ponto-verlopen-vernieuwen-of-stopzetten>), and 14 days ahead for the Ponto link in its switch article (<https://www.moneybird.nl/helpcenter/nl/articles/888894-overstappen-naar-de-bankkoppeling-van-moneybird>). The 14/7/1 schedule above is a proposal; the number of mails is the owner's call.

### 3.8 Disconnect and exit

"Ontkoppelen" in OpenCash, and the exit flow of `docs/ARCHITECTURE.md` 4.11, revoke the integration with the client token and organisation id (`DELETE /organizations/{id}/integration`), which works with an expired token (PC-FAQ). Without that the vereniging keeps paying Ponto (PC-Services, "Billing": "the billing process will continue until you or your customer explicitly revoke the integration or remove all bank accounts"). OpenCash then deletes the refresh token. Imported lines stay; they are bookkeeping.

### 3.9 Personal data and processors

Ponto lines hold counterparty names and IBANs: encrypted per vereniging like uploaded lines (`encryption-scope.md`). Isabel is the vereniging's own payment institution under its own contract (model A in the PSD2 provider research), not OpenCash's sub-processor for the bank data. Isabel receives from OpenCash only the client IP of a "Nu verversen" request and the OAuth redirect. Nothing from Ponto goes to Sentry; errors log the `ibanity-request-id`, the HTTP status and the error `code`.

## 4. Post-quantum: verified again, deviation for the owner

Test on 2026-12-16, OpenSSL 4.1.1, TLS 1.3:

| Host | Offer X25519MLKEM768 only | Offer X25519MLKEM768 then X25519 |
|---|---|---|
| `api.ibanity.com` (the Ponto Connect API) | handshake failure (alert 40) | X25519 |
| `api.myponto.com` | handshake failure (alert 40) | X25519 |
| `authorization.myponto.com` | handshake failure (alert 40) | X25519 |
| `sandbox-authorization.myponto.com` | handshake failure (alert 40) | X25519 |

Commands: `openssl s_client -connect <host>:443 -servername <host> -tls1_3 -groups X25519MLKEM768` and `-groups X25519MLKEM768:X25519 -brief` ("Peer Temp Key: X25519, 253 bits").

Isabel does not offer ML-KEM on any Ponto host. Deviations from `post-quantum-required.md` and `.claude/rules/post-quantum.md` that need the owner's decision:

1. **Outbound key exchange.** OpenCash's client offers X25519MLKEM768 first and falls back to X25519 (`docs/ARCHITECTURE.md` 4.2, `tests/it/tls.rs`), so the leg to Isabel is classical. The data on it is the vereniging's bank data: a "harvest now, decrypt later" target. The rule allows classical exchange only "where a client cannot do better"; here the server cannot.
2. **The TLS client certificate.** Isabel issues it from OpenCash's CSR (Hub-Security). Client authentication signs the handshake with that key, a classical signature OpenCash makes; the rule wants ML-DSA "for any signature OpenCash makes". 4.2 already accepts classical signatures of others (ID tokens, passkeys); this one is OpenCash's own.
3. **Webhook signatures** are RS512 by Isabel: a classical signature of another party, the same class 4.2 already accepts.
4. **Inbound webhooks** reach OpenCash's own TLS, which offers X25519MLKEM768; Isabel's sender will most likely pick X25519. That is a client that cannot do better, which the rule allows.

HTTP request signing (hs2019, RSA-PSS) would be a third classical signature by OpenCash; section 2.2 avoids it because account information needs none per the Ponto Connect pages.

Proposal for the owner: accept 1 and 2 as recorded deviations for the Isabel leg only, with a check that logs the negotiated group of the Ponto API at startup and a tracker issue rechecked each release, and ask Isabel for its hybrid TLS plans in the same mail as the price question. The alternative is no Ponto link until Isabel supports X25519MLKEM768.

## 5. The owner's steps

### 5.1 Sandbox, now

1. Create a developer account at <https://developer.isabel.eu> (Hub-GS). Make a team for the stichting now (Hub-GoLive asks for one before live) and invite a second member (PC-GoLive recommends more than one user and safe storage of second-factor recovery codes).
2. Create a **sandbox application**, open it, and activate **Ponto Connect** (Hub-GS).
3. Credentials tab: generate the sandbox TLS certificate, choose a passphrase, download the certificate and private key (Hub-GS, Hub-Security). Store the two files outside the repository, for example in `~/.config/opencash/ponto-sandbox/`.
4. Ponto Connect product, security tab: add the redirect URIs (PC-GS):
   - `http://localhost:8000/integrations/ponto/callback` (local, `APP_URL` in `.env.example`)
   - the staging host's `/integrations/ponto/callback` if one exists.
   The same URI also serves the reauthorization return, which OpenCash passes per request as `redirectUri`.
5. Webhooks tab (Hub-Webhooks): Isabel must reach the URL, so `localhost` cannot receive them. Register the staging host's `/api/webhooks/ponto` when there is one; locally the scheduled fetch and recorded webhook fixtures in the tests cover it. Subscribe to: `pontoConnect.account.transactionsCreated`, `account.transactionsUpdated`, `account.detailsUpdated`, `account.reauthorized`, `synchronization.failed`, `integration.created`, `integration.revoked`, `integration.accountAdded`, `integration.accountRevoked`, `organization.blocked`, `organization.unblocked`. Not the pending-transaction or payment-request events.
6. In the stichting's Ponto dashboard, sandbox mode: link a few fake bank accounts (digipass `123456`) to act as the test vereniging (PC-Services, "Sandbox"). The existing custom integration is not used; it can be deleted.
7. Put the values in the local environment file (you edit it; never in chat):
   `PONTO_CLIENT_ID`, `PONTO_CLIENT_SECRET`, `PONTO_APPLICATION_ID`, `PONTO_CERTIFICATE_PATH`, `PONTO_PRIVATE_KEY_PATH`, `PONTO_PRIVATE_KEY_PASSPHRASE`, `PONTO_API_URL=https://api.ibanity.com`, `PONTO_AUTHORIZATION_URL=https://sandbox-authorization.myponto.com/oauth2/auth`. The implementing change adds them to `.env.example` with empty values.
8. Tell us only: "done", and the paying model the portal showed when Ponto Connect was activated, if it asked.

### 5.2 Live, before go-live

1. In the team space, create a **live application** and request access to Ponto Connect; the team form asks for company details, and "Our staff will quickly get in touch with you to explain the activation procedure" (Hub-GoLive, PC-GoLive). Isabel publishes no review checklist; what it asks of an integrator is only known after that contact. The API Hub terms bind the stichting as developer (<https://apihub.isabel.eu/terms-and-conditions/v3.0>, effective 1 May 2022); Ponto Connect also has "Special Terms and Conditions for Ponto Connect Partner Service" (named in PC-Services), which were not found publicly.
2. In that contact: choose the **Customer Paying Model**; ask the current end-user price per account per month; ask whether account-information calls must be HTTP-signed in live (2.2); ask about hybrid post-quantum TLS on `api.ibanity.com` and the authorization hosts; ask for a DPA or the role split under the AVG.
3. Live certificate: OpenCash generates the private key and CSR on its own server with the commands the portal gives; you paste the CSR into the portal and place the returned certificate on the server (Hub-Security). It lasts a year; the expiry mails go to the team.
4. Security tab of the live product: redirect URI `https://app.opencash.nl/integrations/ponto/callback`. Webhooks tab: `https://app.opencash.nl/api/webhooks/ponto` with the events of 5.1 step 5.
5. Production environment: the live client id, secret, application id, certificate paths and `PONTO_AUTHORIZATION_URL=https://authorization.myponto.com/oauth2/auth`.

## 6. Moneybird's Ponto link, for familiar behaviour

- **Setup:** Instellingen > Bank > Rekeningen > Toevoegen > "Koppel een andere bank" > "Koppel een bestaande rekening"; Moneybird guides the user to Ponto (<https://www.moneybird.nl/helpcenter/nl/articles/208068-bankkoppeling-via-ponto>).
- **Frequency:** "Ponto geeft je transacties vier keer per dag aan ons door", weekends and holidays included (same page).
- **History:** older transactions up to six months back; for older ones, upload an MT940 or CAMT.053 file; pick only the missing period to avoid duplicates (same page).
- **One Ponto account per administration** (same page).
- **Price:** included in the Groei and Compleet plans; payment initiation costs EUR 1 per account per month plus EUR 0.03 per payment, excluding VAT (same page). Moneybird pays Ponto (partner model); OpenCash's vereniging pays itself, so OpenCash must say so at the connect button.
- **Expiry:** maximum 180 days by regulation, possibly shorter per bank; banner 7 days ahead; mails to the administration owner 16, 7 and 1 days ahead and on the day, even with notifications off; renewal under Instellingen > Bank > Rekeningen by giving consent again at Ponto (<https://www.moneybird.nl/helpcenter/nl/articles/208078-koppeling-met-ponto-verlopen-vernieuwen-of-stopzetten>, dated 5 November 2026).
- **Stopping:** "Ontkoppelen" per account, or the whole Ponto link off with a toggle; deleting the administration stops it (same page).
- **Now:** Moneybird offers its own link for ING, Rabobank, ABN AMRO and Knab, renewed every 180 days, and stops the Ponto link automatically after the switch (<https://www.moneybird.nl/helpcenter/nl/articles/888894-overstappen-naar-de-bankkoppeling-van-moneybird>); Moneybird holds its own DNB licence since 2026-09-28 (PSD2 provider research, section 1).

## 7. Open points

For the owner (product, money, legal):

1. The post-quantum deviations in section 4.
2. The end-user price, from Ponto (1.2); the connect screen must show it or point to Ponto's price.
3. The capacity clause "trade, business or profession" for a vereniging (1.2).
4. The expiry mail schedule (3.7).
5. Whether this changes `bank-manual-upload-first.md` ("Do not start PSD2 work") and `integrations.md`; the owner decision of 2026-12-16 suggests yes, and the memory and `docs/ARCHITECTURE.md` section 5 must say so in the same change (`design-record-updated-in-the-same-turn.md`).

To verify in the sandbox (engineering):

6. Sort order of `GET /accounts/{id}/transactions` (2.4).
7. The token-endpoint error for a revoked and for an expired refresh token (2.7).
8. Whether `updated-transactions` also lists created transactions.
9. Synchronization spacing: 5 minutes (migration guide) or 30 minutes (API reference).

To verify with a real bank account: whether `internalReference` equals camt.053 `AcctSvcrRef` for each bank (3.5), and how far back Ponto returns history on first link.

To vendor: the Ponto Connect v2 API reference and services pages, the Hub security and webhook pages, and Ponto's terms v5.0, under `docs/specs/` with a fetch script and `PROVENANCE.md` (`vendored-inputs.md`). The pages are a JavaScript app, so the script needs to fetch the rendered text or the OpenAPI file the reference links to ("OpenAPI" in PC-API's language menu); the licence is not stated, so cache only.
