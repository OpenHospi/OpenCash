<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# An MCP server for OpenCash: design

Date: 2026-12-20. Owner request of the same day: OpenCash gets a Model Context Protocol (MCP) server that each vereniging switches on or off itself, signed in with OAuth 2 and never with an API key, through which Claude or another client can do nearly all of the bookkeeping. This page is the design and its evidence; `docs/ARCHITECTURE.md` 4.15 records the decisions, the parent issue is #1135. The product questions the sources do not settle are in section 9; the owner accepted every recommendation on 2026-12-20.

## 1. Sources

Every source is vendored at the pin `docs/VERSIONS.md` records.

| Short | Source | Path |
|---|---|---|
| MCP | Model Context Protocol, revision 2026-07-28 (the newest release on 2026-12-20) | `docs/specs/mcp/docs/specification/2026-07-28/` |
| MCP-Auth | MCP 2026-07-28, Authorization and its three sub-pages | `…/basic/authorization/` |
| MCP-BP | MCP 2026-07-28, Security Best Practices | `docs/specs/mcp/docs/docs/2026-07-28/tutorials/security/security_best_practices.mdx` |
| MCP-HTTP | MCP 2026-07-28, Streamable HTTP | `…/basic/transports/streamable-http.mdx` |
| MCP-Tools | MCP 2026-07-28, Tools | `…/server/tools.mdx` |
| OAuth 2.1 | `draft-ietf-oauth-v2-1-13` (the revision MCP cites) and `-18` (newest) | `docs/specs/ietf-drafts/` |
| CIMD | `draft-ietf-oauth-client-id-metadata-document-00` (cited by MCP) and `-03` (newest) | `docs/specs/ietf-drafts/` |
| RFCs | 6749, 6750, 7009, 7591, 7636, 8414, 8707, 9207, 9449, 9700, 9728 | `docs/specs/rfc/` |
| ASVS | OWASP ASVS 5.0.0, chapter V10 (OAuth and OIDC) | `docs/specs/owasp-asvs/5.0/en/0x19-V10-OAuth-and-OIDC.md` |
| LR | laravel-rust 0.4.0 bundled docs | `docs/specs/laravel-rust-docs/` |

## 2. What MCP 2026-07-28 asks of a remote server

- **Stateless.** Revision 2026-07-28 removed the `initialize` handshake and the `Mcp-Session-Id` header; every request carries its protocol version and client capabilities in `_meta`, and a server processes each request on its own (MCP `changelog.mdx` major changes 1, 2; `basic/index.mdx` "Statelessness"). A server must implement `server/discover` (changelog 3). For OpenCash this means one HTTP POST is one JSON-RPC request handled by one handler, with no MCP session table.
- **Transport.** One endpoint path; POST with a single JSON-RPC message; the server answers with `application/json` or an SSE stream and the client must accept both; the server must validate a present `Origin` header and answer `403` when it is invalid (MCP-HTTP "Security & Endpoint", "Sending Messages"). `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers are required and must match the body (MCP-HTTP "Request Metadata").
- **Authorization is optional, but when an HTTP server supports it, it SHOULD follow MCP-Auth.** The server is an OAuth 2.1 resource server; the authorization server may be the same service (MCP-Auth "Roles").
  - The resource server **must** serve RFC 9728 protected resource metadata naming at least one authorization server, through the `WWW-Authenticate` header or the well-known URI (`authorization-server-discovery.mdx`).
  - The authorization server **must** implement OAuth 2.1 and serve RFC 8414 or OpenID Connect Discovery metadata; it **should** support Client ID Metadata Documents and **may** support Dynamic Client Registration, which 2026-07-28 deprecates (MCP-Auth "Overview" 1 to 5; changelog "Deprecated" 4).
  - Clients must send the RFC 8707 `resource` parameter; the server **must** check that a token was issued for it as audience and **must not** accept or pass through any other token (MCP-Auth "Resource Parameter Implementation", "Token Handling").
  - The authorization server **should** send `iss` in the authorization response (RFC 9207) and advertise it (MCP-Auth "Authorization Response Validation").
  - Short-lived access tokens **should** be issued; for public clients refresh tokens **must** rotate (`security-considerations.mdx` "Token Theft"). PKCE with `S256` (ibid. "Authorization Code Protection"); exact redirect URI matching (ibid. "Open Redirection"); for CIMD, SSRF protection, a warning for localhost-only redirect URIs and the redirect host shown on the consent screen (ibid. "Client ID Metadata Document Security").
  - `401` for a missing or bad token with `resource_metadata` and, ideally, `scope` in the challenge; `403` with `error="insufficient_scope"` for missing scope (MCP-Auth "Scope Selection Strategy", "Error Handling").
- **Tools.** `tools/list` must not vary per connection but **may** vary by the authorization on the request, "returning only the tools the caller's granted scopes permit"; tools should come back in a deterministic order (MCP-Tools "Capabilities"). There **should** always be a human in the loop who can deny a tool call; that is the client's job (MCP-Tools "User Interaction Model"). Annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`) are hints the client must treat as untrusted (MCP-Tools "Tool"). State across calls uses explicit handles that the server authorizes on every call (MCP-Tools "Stateful Tools"; MCP-BP "State Handle Hijacking").

## 3. Framework and library check

`framework-capabilities-first.md` asks for this before own code.

- **laravel-rust 0.4.0** has no OAuth authorization server and no MCP support: neither appears in the bundled docs nor in its `CHANGELOG.md` (searched for "oauth", "mcp", "bearer", "api token"). It does have what the resource side needs: a `RequestGuard` that authenticates a stateless request from `request.bearer_token()`, with the advice to store a SHA-256 of each token, scopes shared with the handler through request extensions, and a `401` with `WWW-Authenticate: Bearer` from the guard (LR `authentication.md` "Request guards"; `requests.md`). Rate limiting with `429` and `Retry-After` is built in (LR `rate-limiting.md`). Its social login is an OAuth *client* only (LR `social-login.md`).
- **`rmcp`**, the official Rust SDK (`modelcontextprotocol/rust-sdk`), version 3.16.0 of 2026-12-17, Apache-2.0 (allowed by `deny.toml`), MSRV 1.88, checked live with `cargo info rmcp` and the crates.io API on 2026-12-20. Its `ProtocolVersion::LATEST` is `2026-07-28`. It ships model types, macros for tool definitions and a Streamable HTTP server as a Tower service (feature `transport-streamable-http-server`), whose default `allowed_hosts` is only the loopback names. The laravel-rust docs describe Tower *layers* as middleware (LR `middleware.md` "Tower layers") but not mounting a Tower *service* as a route, so mounting rmcp's server would step outside the documented framework surface and around its guards, rate limits and error handling.
- **Decision (engineering, recorded for #1138):** `/mcp` is an ordinary framework route with its own handler, the bearer `RequestGuard` and the framework's rate limiter. Because 2026-07-28 is stateless and these methods need no stream, the handler parses one JSON-RPC request and answers `application/json`. Whether it uses `rmcp`'s model types (default features off) or own serde types is decided at build time against the then-current crate, checked live; the transport and the dispatch stay ours, because they are small and they must run inside the framework's request pipeline.

## 4. OpenCash as the authorization server

OpenCash already is an OAuth and OIDC *client* to each vereniging's issuer (`docs/ARCHITECTURE.md` 4.4). For MCP it also becomes an authorization server, with one issuer, `https://app.opencash.nl`, for every vereniging. The user signs in with OpenCash's own sign-in (passkey or the vereniging's issuer), so the authorization server never handles a password and never trusts the MCP client with the user's identity.

### 4.1 Endpoints and metadata

| Endpoint | Source |
|---|---|
| `GET /.well-known/oauth-authorization-server` | RFC 8414 section 3; MCP-Auth discovery order uses this first |
| `GET /oauth/authorize` (consent page, Inertia) | OAuth 2.1 section 4.1.1 |
| `POST /oauth/token` | OAuth 2.1 sections 3.2, 4.1.3, 4.3 |
| `POST /oauth/revoke` | RFC 7009 |

Metadata: `issuer`, the three endpoints, `response_types_supported` `["code"]`, `grant_types_supported` `["authorization_code","refresh_token"]`, `code_challenge_methods_supported` `["S256"]` (MCP clients must refuse a server without it, `security-considerations.mdx`), `token_endpoint_auth_methods_supported` `["none"]`, `client_id_metadata_document_supported` `true` (`client-registration.mdx` "Advertising CIMD Support"), `authorization_response_iss_parameter_supported` `true` (RFC 9207 section 3), `scopes_supported`. No `registration_endpoint`.

The admin host never serves any of these routes, as it serves no app route today (`docs/ARCHITECTURE.md` 4.1).

### 4.2 Client registration: Client ID Metadata Documents only

MCP recommends CIMD for the common case where client and server have no prior relationship and deprecates Dynamic Client Registration (`client-registration.mdx`). OpenCash supports CIMD only:

- A `client_id` that is an `https` URL with a path is fetched through the existing SSRF-safe outbound client (`src/outbound.rs`: public addresses only, no redirects, no proxy; ASVS 5.0 1.3.6), never resolving to a special-use address (CIMD-03 section 10.7, RFC 6890), with `Accept: application/json`, a short timeout and a 5 KB read cap (CIMD-03 section 10.11). The document's `client_id` must equal the URL exactly; `client_name` and `redirect_uris` are required; it is cached as HTTP cache headers allow, at most 24 hours (CIMD-00 sections 4 and 6; `client-registration.mdx` "For Authorization Servers").
- The `redirect_uri` must match an entry exactly (ASVS 5.0 10.4.1; OAuth 2.1 section 2.3.1), except the port of a loopback `http://127.0.0.1` or `http://[::1]` URI, which OAuth 2.1 requires to vary (`-18` section 8.4.2).
- A client whose redirect URIs are all loopback gets a visible warning on the consent screen, and the redirect host is always shown (`security-considerations.mdx` "Localhost Redirect URI Risks"; MCP-BP "Localhost Redirect URI Impersonation").
- No domain allowlist: any `https` client may ask, and the user decides on the consent screen (`security-considerations.mdx` "Trust Policies" allows either). The penningmeester sees every connected client per user (section 7).
- Why not DCR: it is deprecated in this revision, and unauthenticated DCR would need the extra controls of ASVS 5.0 10.4.7 for a table of clients anyone can fill. Pre-registration is not offered either: OpenCash has no relationship with any client vendor. A client that supports neither CIMD nor pre-registration cannot connect; #1136 re-checks the main clients before it ships.

### 4.3 The flow

```mermaid
sequenceDiagram
    accTitle: An MCP client connects over OAuth 2.1
    participant U as User (browser)
    participant C as MCP client
    participant O as OpenCash (AS and /mcp)
    C->>O: POST /mcp without token
    O-->>C: 401, WWW-Authenticate: Bearer resource_metadata=…, scope=…
    C->>O: GET /.well-known/oauth-protected-resource/mcp
    C->>O: GET /.well-known/oauth-authorization-server
    C->>U: open /oauth/authorize?client_id=<CIMD URL>&code_challenge=…&resource=https://app.opencash.nl/mcp
    U->>O: authorize request
    O->>C: GET CIMD document (SSRF-safe)
    O-->>U: sign in (passkey or issuer) if no session, then consent page
    U->>O: approve
    O-->>U: redirect with code, state, iss
    U->>C: code
    C->>O: POST /oauth/token (code, code_verifier, resource)
    O-->>C: access token (10 min), refresh token
    C->>O: POST /mcp with Bearer token
```

- **Authorization request.** `response_type=code`; `code_challenge` with `S256` is required and `plain` refused (ASVS 5.0 10.4.6; OAuth 2.1 section 4.1.1); `resource` must be `https://app.opencash.nl/mcp` (RFC 8707 section 2; MCP-Auth "Canonical Server URI"); `scope` must be a subset of `scopes_supported`. A malformed request with a valid redirect URI is answered on the redirect with `iss`; one without a valid redirect URI is shown as an error page and never redirected (OAuth 2.1 section 4.1.2.1; `-18` section 7.13.2).
- **Sign-in.** The consent page needs a signed-in session in the vereniging. One account per vereniging (`docs/ARCHITECTURE.md` 4.4) means the grant belongs to the vereniging the session is in; the page names it, and the account switcher picks another. A session older than the recent-authentication window asks for a fresh passkey or issuer sign-in first (ASVS 5.0 7.5.3, re-authentication before a sensitive change).
- **Consent.** ASVS 5.0 10.7.1 and 10.7.2: the client's `client_name`, the host of its `client_id`, the host of the redirect URI, the vereniging, the scopes in words, and how long the connection lasts. CIMD-03 section 10.12 scopes any remembered decision to the pair of client and resource; OpenCash remembers nothing and asks every time a new grant is made.
- **Code.** 256 random bits, stored as SHA-256, single use, 60 seconds (ASVS 5.0 10.4.3 sets 1 minute for Level 3), bound to client, redirect URI, challenge, resource, scopes, user and vereniging. A second redemption revokes every token issued from it (ASVS 5.0 10.4.2).
- **Tokens.** Opaque: 256 bits from the CSPRNG, base64url, stored only as SHA-256, looked up by hash. The access token lives 10 minutes (OAuth 2.1 section 7.1.3.5 "Issue short-lived bearer tokens"; `security-considerations.mdx` "Token Theft"). The refresh token rotates on every use, and a refresh token that was already rotated revokes the whole grant (OAuth 2.1 section 4.3.1; ASVS 5.0 10.4.5 allows rotation for Level 1 and 2). It has an idle and an absolute expiry (ASVS 5.0 10.4.8); idle 14 days and absolute 90 days (decision 5).
- **Why opaque and not JWT.** The resource server and the authorization server are the same application and database, so a lookup by hash costs one indexed query, revocation is immediate (ASVS 5.0 10.4.9) and the audience is a column, not a claim to parse (ASVS 5.0 10.3.1). OpenCash signs nothing today, and any signature it adds must be ML-DSA (`.claude/rules/post-quantum.md`); an opaque token needs no signature at all, so the post-quantum requirement is met by TLS alone (X25519MLKEM768, as for every other request). RFC 9068 JWT access tokens and RFC 7662 introspection would add parts nothing needs.
- **Revocation.** RFC 7009 at `/oauth/revoke`; revoking a refresh token ends its grant.

### 4.4 Scopes

Few, coarse scopes that a person can read on a consent screen, following MCP-BP "Scope Minimization" (no omnibus scope, read separate from write):

| Scope | What it allows, never more than the role |
|---|---|
| `declaraties` | submit own declaraties and read their status (every member) |
| `boekhouding:lezen` | read what the role reads: ledger, Te verwerken, reports, kostenplaatsen, budgets, declaraties, document metadata |
| `boekhouding:schrijven` | change what the role may change, as listed in section 6 |

`scopes_supported` in the resource metadata lists `declaraties` and `boekhouding:lezen`; `boekhouding:schrijven` is asked for through a step-up `403 insufficient_scope` the first time a write tool is called (MCP-Auth "Step-Up Authorization Flow"). `offline_access` is not used; refresh tokens are the authorization server's choice (MCP-Auth "Refresh Tokens").

## 5. The resource server: `/mcp`

- **Canonical URI** `https://app.opencash.nl/mcp`; RFC 9728 metadata at `/.well-known/oauth-protected-resource/mcp` and at the root (`authorization-server-discovery.mdx`).
- **The guard.** A `RequestGuard` (LR `authentication.md`) reads the bearer token, finds its hash, checks expiry, revocation, the `resource`, the vereniging's switch and the vereniging's state (a suspended or leaving vereniging reads only, as in the app), loads the user, and puts the grant (scopes, client, grant id) into the request extensions. The request then runs in that vereniging under row-level security exactly as a session request does (`VerenigingId::scope`; `.claude/rules/tenant-isolation-and-encryption.md`). Every failure is `401` with `resource_metadata` (RFC 6750 section 3; RFC 9728 section 5.1).
- **The role is read on every call**, never copied into the token: a role changed or revoked a second ago is the role that counts (ASVS 5.0 10.3.2). A single-factor member (`amr` `["pwd"]`) has no role in OpenCash, so the token of such a user can only ever do what `declaraties` allows (`.claude/memory/member-single-factor-scope.md`).
- **Origin.** A browser never calls `/mcp` with cookies, so CSRF does not apply; a present `Origin` that is not OpenCash's own is refused with `403` (MCP-HTTP "Security & Endpoint").
- **Methods.** `server/discover`, `tools/list`, `tools/call`. No resources, prompts, sampling, elicitation or subscriptions; nothing in the bookkeeping needs them. `tools/list` returns only what scopes and role allow, in a fixed order (MCP-Tools "Capabilities").
- **Rate limits** per grant and per client address with the framework's limiter, separate for reads and writes; exact numbers are engineering, set in #1138 with environment variables as the sign-in limits are.
- **Logging and telemetry.** Logs and traces carry request id, grant id, vereniging id, tool name, status and duration; never tool arguments, results, client-supplied text, tokens, names or amounts (`.claude/rules/reliability.md` "Observability"; ASVS 5.0 16.2.5). The OpenTelemetry `_meta` trace keys are accepted (changelog minor 2) but never carry data into Sentry.

## 6. The tools

Each tool is a thin adapter: it validates its arguments with the same input types the handler uses (`Valid<T>`), calls the same model function or action, and lets the same policy refuse. There is no second implementation of a rule (`.claude/memory/least-code.md`). Amounts are integer cents and dates ISO 8601 (`.claude/rules/reliability.md`). Write tools take an idempotency key, so a client that retries after a dropped stream (2026-07-28 removed resumability, changelog major 9) books once.

| Area | Read tools (`boekhouding:lezen`) | Write tools (`boekhouding:schrijven`) |
|---|---|---|
| Rekeningschema | list accounts with RGS code, number, active | none (the setup is the penningmeester's in the app) |
| Boekingen | list entries of a boekjaar with search and paging; one entry with lines and document metadata | save a concept; post a booking (decision 1); post a correction of a posted entry, which is a new entry |
| Te verwerken | list open bank lines, Congressus invoices and Mollie items with their proposals | book a line (with its proposal or a split), skip, mark as duplicate |
| Relaties | list and search | create, change |
| Kostenplaatsen | list with subkostenplaatsen and budgets | create a subkostenplaats |
| Rapporten | balans, staat van baten en lasten, per kostenplaats, btw-overzicht, budget against actual | none |
| Declaraties | own (`declaraties`), all for a role that reads them | submit own with receipt (`declaraties`); approve or reject, penningmeester only, never one's own (decision 6) |
| Documenten | metadata only, with a link that opens in the app | upload and link to an entry |
| Boekjaren | list with status | none |

**Never through MCP:** closing or reopening a boekjaar, payment files and their release, roles, invitations, passkeys and recovery, settings, integrations and their keys, the MCP switch itself, leaving and deletion, the full export, anything of the admin dashboard, and anything of another vereniging. These either move money, change who has access, or cannot be undone, and the app asks a second person or a fresh passkey for several of them; an agent should not be the path around that.

**Warnings stay warnings.** Where the app warns and lets a person override with a reason (over budget, a late declaratie, a missing invoice detail), the tool returns the warning as its result without booking; the client calls again with an explicit `bevestig` argument and the reason, which is stored as the app stores it (`.claude/memory/people-decide-opencash-reminds.md`). Where the app prevents a problem by design, the tool does the same (`.claude/memory/prevent-dont-ask-the-user.md`).

**Audit.** Every write writes the same audit record as the app, in the same transaction, with one more id: the grant it came through (an id, not personal data, so the hash chain keeps holding ids only; `.claude/rules/reliability.md` "Audit trail"). The entry and the audit view show `via <client name>`. Posted entries stay immutable; the database refuses any change whatever the path.

## 7. The switch, roles and connected clients

- **The switch "MCP-koppeling"** sits on Instellingen, Koppelingen as one more card in the catalogue (`docs/ARCHITECTURE.md` 5, #909). It is off by default. Turning it off revokes every grant, code and token of the vereniging in one transaction. While it is off, the consent page says so and grants nothing, and `/mcp` answers `401`. The penningmeester alone switches it (decision 3), because `LedgerPolicy::configure` already gives the penningmeester alone the setup of the books and the integrations (the issuer link, Mollie, Ponto), and the change is mailed to the bestuur, as the hardware-key setting is (`docs/ARCHITECTURE.md` 4.4).
- **Who may connect:** every role, each within its own rights (decision 2); the switch is per vereniging only (decision 4), and the bestuur gets a mail only when the switch changes (decision 8).
- **Lists.** Mijn account lists the user's own connected clients (client name and host, scopes, connected on, last used) with Intrekken (ASVS 5.0 10.4.9, 10.7.3). The penningmeester sees every connected client of the vereniging with the user's name and can revoke any.
- **Grants end with access.** A role change, a revoked role, a passkey reset, "Overal uitloggen" and the end of an account end the user's grants in the same transaction, as they end sessions (`docs/ARCHITECTURE.md` 4.4, #414).

## 8. Threat model

| Threat | Source | Mitigation |
|---|---|---|
| Prompt injection through ledger text: a bank line, relatie name, receipt description or document that tells the model to book or reveal something | MCP-Tools "User Interaction Model" (human in the loop); MCP-BP | Text written by members, banks or counterparties only ever comes back in structured data fields, never in tool names, descriptions or instructions, and every tool description says that field contents are untrusted data. The token can do only what the user's role allows, every write is audited with the grant, posted entries never change, the irreversible and access-changing actions are not tools (section 6), and warnings need an explicit confirmation. The client must keep a person in the loop; the user documentation says so (#1142). OpenCash cannot stop a model from following text; it limits what following it can do. |
| Confused deputy | `security-considerations.mdx` "Confused Deputy Problem"; MCP-BP | OpenCash is not a proxy to a third-party API and does not pass tokens on; it obtains consent per grant on its own page, and it never accepts a token issued for another resource (RFC 8707; ASVS 5.0 10.3.1). |
| Token passthrough | MCP-Auth "Token Handling"; MCP-BP "Token Passthrough" | Only tokens OpenCash issued for `https://app.opencash.nl/mcp` are accepted; outbound calls (Mollie, Congressus, Ponto) use their own credentials. |
| Token theft | `security-considerations.mdx` "Token Theft"; OAuth 2.1 section 7.1 | 10-minute access tokens, rotating refresh tokens with replay detection, stored only as hashes, never logged, revocable by the user, the penningmeester and the switch. Sender-constrained tokens (DPoP, RFC 9449) are not required, because MCP defines no DPoP and common clients do not send it; that is the recorded ASVS Level 3 deviation of decision 7. |
| Authorization code interception and injection | `security-considerations.mdx`; RFC 9700 | PKCE S256 required, 60-second single-use codes bound to the client and redirect URI. |
| Mix-up | MCP-Auth "Authorization Response Validation"; RFC 9207 | `iss` in every authorization response, advertised in the metadata. |
| Open redirect and phishing through a lookalike client | `security-considerations.mdx` "Open Redirection", "Localhost Redirect URI Risks"; CIMD-03 sections 10.6, 10.10 | Exact redirect matching; the client host and the redirect host on the consent page; a warning for loopback-only clients; a logo is not shown (CIMD-03 section 10.9 warns about it), so a client cannot borrow another's look. |
| SSRF through a Client ID Metadata Document | CIMD-03 section 10.7; MCP-BP "SSRF" | The outbound client that already guards issuer and webhook URLs: public addresses only, no redirects, size and time caps. |
| State handle hijacking | MCP-BP "State Handle Hijacking" | No handles: a tool names an entry or line by its id, and every call is authorized against the token's user and vereniging under row-level security. |
| Cross-tenant access | `.claude/rules/tenant-isolation-and-encryption.md` | The grant fixes the vereniging; the request runs under row-level security in it; negative tests per tenant (#1141). |
| Admin or platform access | `.claude/memory/admin-never-reads-ledger.md` | The admin host has no OAuth or MCP route; the admin database user has no right on the new tables beyond what the metadata view needs (none). |
| Abuse and cost | ASVS 5.0 2.4.1 | Rate limits per grant and address; Client ID Metadata Document fetches cached and capped. |
| Data in telemetry | `.claude/rules/reliability.md` | Section 5, with a test (#1138). |

Data protection: a connected client is a recipient the user chooses, so the ledger data it reads leaves OpenCash under the vereniging's own responsibility, as with a screen share or an export. Whether the privacy statement and the verwerkersovereenkomst need a sentence on this is checked in the user documentation issue (#1142).

## 9. Owner decisions (2026-12-20)

The owner accepted each recommendation below as written on 2026-12-20 (#1135); the right column is now the decision.

| # | Question | Decision |
|---|---|---|
| 1 | May an AI client post a booking directly, or only save it as a concept that a person posts in the app? | Post directly, within the user's booking right, with `via <client>` on the entry and in the audit log. The owner asked for clients that can do the bookkeeping; posted entries are corrected by a new entry anyway, and Te verwerken lines already carry proposals. |
| 2 | Which roles may connect a client? | Every role, each limited to its own rights: members with `declaraties` only, read roles with `boekhouding:lezen` only, booking roles with both. Nothing new to explain, and the policies already draw the lines. |
| 3 | Who switches the MCP-koppeling on and off? | The penningmeester alone, with a mail to the bestuur on every change, as for the other integrations. |
| 4 | Is the switch per vereniging only, or also per user? | Per vereniging only; the penningmeester sees and revokes each user's connections, which covers the per-user case without a second switch. |
| 5 | How long does a connection last before the user approves again? | Refresh token idle expiry 14 days and absolute expiry 90 days, then consent again. Shorter breaks scheduled agents; longer outlives a bestuur year's attention. |
| 6 | May a client approve or reject declaraties and release payment files? | Approve and reject: yes, for the penningmeester, as in the app (and never one's own). Payment files: no, they move money. |
| 7 | ASVS Level 3 (DPoP, PAR, 1-minute codes) for this authorization server, or Level 2 with a recorded deviation? | Level 2 for sender-constraining and PAR, recorded as a deviation with the mitigations of section 8, re-checked at each MCP revision; keep the Level 3 items that cost nothing (60-second codes, `iss`, exact redirects). Requiring DPoP or PAR today would shut out every common MCP client. |
| 8 | Does the bestuur get a mail when someone connects a client, or only when the switch changes? | Only when the switch changes; the list on the settings page shows each connection. |

## 10. Build order

The sub-issues of #1135, each blocked by the one before where it depends on it: the authorization server (#1136); the switch and the lists (#1137) and the `/mcp` endpoint (#1138); the read tools (#1139); the write tools (#1140); the security review and isolation tests (#1141); the user documentation (#1142); and, only once the server is live, the line on the landing page (#1143).
