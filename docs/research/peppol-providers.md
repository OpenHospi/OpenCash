<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Receiving e-invoices over Peppol: which service providers OpenCash supports first

Date: 2026-12-20. Issue: #1155. The owner decisions of 2026-12-20 are on the
issue and in `docs/ARCHITECTURE.md` 5.3: no own Access Point and no own PKI;
each vereniging contracts with and pays its own Peppol service provider and
links it under Koppelingen, the way it links Ponto. This page chooses which
providers OpenCash builds against first. Every claim names its source; the
sources are cached under `docs/specs/peppol-network/` and
`docs/specs/peppol-providers/` (cache only, the pins are in
`scripts/vendor/cached-pages.sh`). Everything a provider says about itself is
the provider's own claim.

## 1. Why a provider, and what the network asks of it

- **Access only through a certified provider.** peppol.nl, "Aansluiten op
  Peppol als softwareleverancier": "Om toegang te krijgen tot het
  Peppol-netwerk, heeft u een Peppol Access Point nodig. Dit toegangspunt kan
  alleen worden verkregen via een gecertificeerde serviceprovider." Route 1 is
  "een API-koppeling van een serviceprovider"; routes 2 and 3 make the software
  vendor a service provider itself, which needs OpenPeppol membership and the
  NPa conditions.
- **Becoming a provider is out of reach.** NPa, "Aanmelden als
  serviceprovider": a Peppol Service Provider Agreement with the NPa,
  OpenPeppol membership with yearly fees, and an ISO 27001 certificate or a
  third-party memorandum; OpenPeppol made ISO/IEC 27001 mandatory worldwide
  with a deadline of 1 October 2027. A small volunteer team cannot carry that,
  so the owner ruled it out.
- **The provider contracts with the end user.** Service Provider Agreement
  v4.0.2 §9.2: "The Peppol Service Provider shall ensure that there is a
  contractual relationship in place with the End User, either directly with the
  Peppol Service Provider or indirectly through an intermediary". Internal
  Regulations Part II v5.0.0 §3.3.1: the provider must know the legal
  identifier, legal name and address of every end user it serves, "directly or
  indirectly through intermediaries". With the vereniging contracting the
  provider directly, OpenCash is no intermediary and carries no KYC duty.
- **Dutch identifiers and format.** NL PASR §1: "Service providers MUST
  register end users with at least scheme ID NL:KVK (0106) or NL:OIN (0190) or
  NL:VAT (9944)"; IBAN or GLN only for an end user that cannot obtain one of
  those. §6: "Service providers MUST register each end user that receives
  invoices with document type NLCIUS (currently SI-UBL 2.0)." The owner
  allows Peppol only with a KvK number or btw-nummer (decision 4), so every
  supported provider must register 0106 and 9944 and receive SI-UBL 2.0.
- **The law that comes.** peppol.nl news of 17 September 2026: the cabinet
  wants e-invoicing between businesses mandatory from 1 July 2030 and expects
  to send the bill to the Tweede Kamer before summer 2027. It names no
  network. Sending stays unplanned until the law passes (decision 5).

## 2. The criteria

From the issue: on the NPa list; a documented inbound API with webhooks or
polling; one account per vereniging, contracted by the vereniging; processing
in the EU; SI-UBL 2.0 and Peppol BIS 3.0 received; OAuth preferred over an API
key. Two follow from the owner's model:

- The API must be open to the vereniging's own account. A provider whose API
  is sold only to software partners on a partner contract makes OpenCash the
  contracting party, which the owner's model excludes.
- A small vereniging must be able to use it at little or no cost, because the
  vereniging pays (OpenCash names no price and never bills).

## 3. The candidates

The NPa list ("Aansluiten op Peppol via een serviceprovider") had 68 entries on 2026-12-20.
Most are enterprise or ERP vendors without a public API. These have a public
API description and were read:

| Provider | NPa-listed | Inbound API | Auth | Account model | EU | NL format | Price for a small vereniging |
|---|---|---|---|---|---|---|---|
| Recommand (BRBX BV, BE) | yes, "Recommand (BRBX)" | webhooks (`document.received`, HMAC-SHA256 `X-Signature`) and polling (`GET /api/v1/inbox`, unread only); `GET /api/v1/documents/{id}` returns the raw UBL in `xml` | OAuth 2.1, authorization code with PKCE S256, public client, refresh tokens; API key for own use | own team per customer; the user grants an app one or more teams | yes, EEA hosting | SI-UBL 2.0 and BIS 3.0, registers 0106, 0190, 9944 | free tier of 25 documents a month |
| Billit (Billit NV, BE) | yes | polling queue (`GET /v1/peppol/inbox`, 10 items, then confirm); webhooks for status | OAuth 2.0 authorization code with refresh tokens; the OAuth client is requested from Billit | own Billit subscription per company | subprocessors in IE, BE, NL, LV, FR, plus Entrust in England | not stated on the pages read | from €6.90 a month for 25 documents (yearly) |
| B2Brouter (ES) | yes | webhooks, events | API key `X-B2B-API-Key`, per group of accounts | group with accounts; end-customer keys not described | not stated | BIS 3.0; SI-UBL not stated | Basic free up to 24 transactions a year |
| eConnect (NL) | yes | webhooks (`InvoiceReceived`, HMAC-SHA256) | OAuth 2.0 client credentials | the PSB API is for "softwarepartners, white-label aanbieders en enterprises" on a yearly reservation, default term three years | not stated | yes | partner contract |
| Storecove (NL) | yes | webhooks per legal entity, set up through support | API key | the integrator creates legal entities under its own key | not read | not read | the API documentation now sits behind a login; not evaluated |
| Visma Maventa / Inexchange | yes | webhooks, vendor webhooks | OAuth 2.0 client credentials with a vendor API key | own company account plus a vendor key that Maventa issues after a partner request | not read | not read | partner programme |
| Peppyrus (Tigron) | yes | not read | not read | not read | not read | not read | the site refuses automated readers, so its terms cannot be cached or checked |

Digiteal and Ademico describe their Peppol API for software vendors ("Peppol
Access Point voor software", "Peppol API"); both sell to the integrator,
like eConnect's PSB.

### 3.1 Recommand

Sources: `docs.recommand.eu` "OAuth for apps", "Receiving documents",
"Working with webhooks"; `recommand.eu` "Netherlands", "Data processing
agreement", "Subprocessors", "Security", "Pricing".

- **Link.** "Let users connect your app to their Recommand teams with OAuth
  2.1, so it acts with the permissions they choose instead of an API key they
  copy." The app is a public client identified by a client metadata URL it
  hosts, or registers dynamically at `/api/core/oauth/register`. PKCE S256 is
  required. Endpoints: `https://app.recommand.eu/oauth/authorize`,
  `/api/core/oauth/token`, `/api/core/oauth/revoke`, discovery at
  `/.well-known/oauth-authorization-server` (RFC 8414). Access tokens last one
  hour; each refresh returns a new refresh token valid for 30 days, and reuse of
  a used refresh token ends the authorization. Revoking the refresh token ends
  the whole authorization. The scopes for reading and marking documents:
  `exchange.documents.read exchange.documents.mark_as_read`; sending starts
  unticked on the consent screen and OpenCash never asks for it.
- **Who holds the grant.** "Each team only gets the permissions the user holds
  in it", and "If they leave the team, they must grant access again after
  rejoining." The grant is tied to the person who linked; when that
  penningmeester leaves the vereniging's Recommand team, the link stops and
  Koppelingen asks the next penningmeester to link again.
- **Receiving.** The inbox returns every unread document, unpaginated;
  "marking documents as read is what keeps the response a sensible size".
  The document carries `id`, `companyId`, `type` (`invoice`, `creditNote` and
  others), `senderId`, `receiverId`, `xml` ("The raw UBL XML"), `validation`
  and `peppolMessageId`. "A document that fails validation is still received
  and stored."
- **Netherlands.** "Built-in validation covers NLCIUS (SI-UBL 2.0) and Peppol
  BIS 3.0"; registration with 0106, 0190 or 9944, "IBAN/GLN only as
  fallback"; ISO/IEC 27001 certified.
- **Data.** The DPA (BRBX BV, Peer, Belgium) "enters into force automatically
  upon acceptance of the Recommand terms and conditions", hosts in the EEA,
  announces new subprocessors in advance, reports a breach within 48 hours and
  deletes within 90 days after the end; Belgian law. Subprocessors: AWS,
  Google Cloud, DigitalOcean, Hetzner and Backblaze in the EU; Cloudflare
  "EU/Global" for DNS and TLS termination; Postmark (USA, SCCs) for mail;
  GitHub (USA/EU) for source code.
- **Price.** A free tier of 25 documents a month, then €0.30 per extra
  document, or €29 a month for 200. "Volume is pooled": a vereniging with its
  own team has its own 25.

### 3.2 Billit

Sources: `docs.billit.be` "OAuth FAQ" and the `GET /v1/peppol/inbox`
reference; `billit.eu` Dutch prices and the Billit NV subprocessor list.

- OAuth 2.0 authorization code with refresh tokens; "Client Credentials Flow"
  is "not supported"; one client serves many companies, each authorising once.
  The client is registered by Billit, and redirect URIs change only through
  Billit Support. PKCE is not mentioned.
- The inbox lists "the first 10 peppol items", downloaded with the file API
  and removed with `POST /v1/peppol/inbox/{inboxItemId}/confirm`. Whether a
  vereniging that also reads its invoices in Billit's own screens gets them in
  this queue is not stated on the pages read.
- No free plan; Peppol is included in every paid plan.

### 3.3 Why not the others

- **eConnect, Digiteal, Ademico, Maventa:** the API is a partner product. The
  software vendor signs the contract (eConnect: a three-year yearly
  reservation) and the vereniging's link runs through OpenCash's account. That
  makes OpenCash the intermediary of SPA §9.2 and IR §3.3.1, which decision 2
  excludes.
- **Storecove:** the integrator creates legal entities under one key and
  webhooks are set up through support; the public documentation moved behind
  a login, so nothing can be pinned.
- **B2Brouter:** an API key per group, no OAuth, and the pages read state
  neither SI-UBL 2.0 nor the hosting location.
- **Peppyrus:** its site refuses automated readers, so its API and terms
  cannot be cached or cited.

## 4. Recommendation

1. **Build against Recommand first.** It is the only candidate that meets
   every criterion: NPa-listed, ISO 27001, OAuth 2.1 with PKCE where the
   vereniging grants its own team, webhooks and polling, the raw UBL in the
   response, SI-UBL 2.0 and BIS 3.0 with 0106 and 9944, EEA hosting under a
   published DPA, and a free tier that covers a typical vereniging. OpenCash
   asks for `exchange.documents.read exchange.documents.mark_as_read` only.
2. **Billit second, once two points are answered:** whether its Peppol inbox
   delivers to a vereniging that uses Billit's own screens, and on what terms
   Billit issues an OAuth client to OpenCash. Both are questions to Billit,
   not to the owner.
3. **No API-key-only provider for now.** OAuth lets the vereniging see and
   end the grant at the provider; an API key is a secret OpenCash holds for
   it. The owner allowed an encrypted key where a provider offers no OAuth, so
   B2Brouter stays possible if a vereniging asks for it.

## 5. What this means for the build (phase 2 of #1155)

- **Fetching.** The link reads the inbox on a schedule and on Recommand's
  `document.received` webhook, which only queues a read; the webhook body is
  never trusted (`.claude/rules/reliability.md`). Each document is stored once
  per vereniging under the provider's document id (`doc_…`), then marked as
  read; a document read twice books once.
- **Reading.** The `xml` field goes through the same reader and duplicate
  check as the UBL upload (#28), and lands in Te verwerken as a proposed
  purchase booking with the XML as its source document.
- **Gate.** Linking needs a KvK number or a btw-nummer on the vereniging
  (NL PASR §1, decision 4); otherwise the page says to upload.
- **Failure.** A token refused or expired asks the penningmeester to link
  again; an outage shows as "Recommand is niet bereikbaar", never as an
  empty inbox.
- **Post-quantum.** The link to the provider is outside the PQ requirement,
  as for Ponto (decision 3): whether that HTTPS connection is post-quantum is
  the provider's choice.
