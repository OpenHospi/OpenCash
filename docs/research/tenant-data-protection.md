<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Tenant data protection: zero-knowledge or isolated envelope encryption (decision document)

Status: **decided 2026-12-14: option B (D1).** D2 to D5 and D8 to D10
decided 2026-12-15 (`docs/ARCHITECTURE.md` 4.1, 4.11 and 4.14). D6, D7 and
the HSM route of D3 (#96) remain open (section 7, question 1). This
document answers open question 1 in `docs/ARCHITECTURE.md` (section 4.1 and
section 7). Facts were read from the cited sources on 2026-12-14. A claim
marked **(unverified)** could not be confirmed at a primary source; check it
before a design relies on it. Crate and server versions are the latest
published on that date.

## 1. The question and the short answer

The owner's requirements:

1. Platform admins and operators must never be able to read a vereniging's
   bookkeeping.
2. Post-quantum safe: ML-KEM and ML-DSA where asymmetric crypto is used,
   AES-256 at rest.
3. The protection must not obstruct work that runs with no user present:
   Mollie webhooks and Mollie Connect OAuth tokens, the bank import (PSD2
   later), Congressus sync, scheduled jobs, reports (BTW, VPB,
   jaarrekening), and search and filtering in the app.

The question: is zero-knowledge (the server cannot decrypt without a key the
user holds) a hard requirement, or is "technically isolated from admins plus
break-glass with explicit, logged customer consent" enough?

**Recommendation:** do not make zero-knowledge a hard requirement. Build
option B (section 4): per-tenant data keys wrapped by a separate key service
(OpenBao) that the application runtime can use and the admin role cannot,
with break-glass that the key service only honours when the bestuur of the
vereniging has signed a consent. Keep the design open for zero-knowledge on
specific fields or attachments later. Requirement 3 rules out full
zero-knowledge in practice, and the 7-year bewaarplicht plus the yearly
turnover of student boards makes key loss under zero-knowledge a legal risk
for the customer (section 7).

Be honest about what option B gives: it stops the admin dashboard, DBAs,
backup operators, Hetzner staff with disk access and an attacker with a
database dump. It does not, by cryptography alone, stop a person who
controls both the running application code and the key service. That gap is
closed only by organisation (separate people, two-person rule, signed
deploys, audit). Section 3 is explicit about this.

## 2. Context from the architecture

- `docs/ARCHITECTURE.md` 4.1 already proposes a separate admin app with its
  own PostgreSQL user, per-tenant envelope encryption, and break-glass.
- `docs/ARCHITECTURE.md` 4.2 sets TLS 1.3 with X25519MLKEM768, AES-256-GCM at
  rest, and ML-DSA (optionally hybrid with ECDSA P-384) for signatures.
- `.claude/rules/tenant-isolation-and-encryption.md` fixes the interim
  rules: tenant-scoped queries, PostgreSQL row-level security (RLS) as a
  second lock, an admin DB role without ledger privileges, envelope
  encryption with tenant id and row identity as associated data, and "do not
  foreclose zero-knowledge".
- The integrations that run without a user (`docs/ARCHITECTURE.md` section 5,
  `docs/research/psd2-aggregators.md`):
  - **Mollie:** a webhook carries only an object id. Mollie's docs say the
    receiver should "fetch the latest status and process it", so the server
    needs a usable credential at webhook time. Mollie Connect access tokens
    expire after 3600 seconds and "the refresh token does not expire"
    (Mollie docs `reference/webhooks.md`, `reference/oauth-generate-tokens.md`,
    vendored cache, fetched 2026-12-14).
  - **PSD2 aggregator:** scheduled pulls with a stored consent or
    requisition id; consent expires periodically and needs a re-consent flow.
  - **Congressus:** API v30 uses HTTP bearer authentication (the
    `securitySchemes` of the vendored OpenAPI document), so a token per
    tenant is stored and used by a scheduled job.

Every one of these needs the server to hold a secret it can use with no user
present, and to write ledger data (and, for automatic matching of payments
to open contribution invoices, to read ledger data) while nobody is signed
in.

## 3. Threat model

### 3.1 Actors

| # | Actor | What they can do without extra controls |
|---|---|---|
| T1 | Platform admin (dashboard user) | Uses the admin app and its DB role |
| T2 | DBA / person with PostgreSQL superuser | Reads every table; superusers and roles with `BYPASSRLS` bypass RLS, and table owners bypass it unless `FORCE ROW LEVEL SECURITY` is set ([PostgreSQL docs, Row Security Policies](https://www.postgresql.org/docs/current/ddl-rowsecurity.html)) |
| T3 | Hetzner (staff, hypervisor, disk, legal process in DE/FI) | Physical and hypervisor access to disks and memory of cloud servers |
| T4 | Backup operator / leaked backup | Reads database and object-storage backups |
| T5 | Attacker with a DB dump (SQL injection, stolen credentials, lost backup) | Offline access to all rows |
| T6 | Attacker with remote code execution in the app | Runs code with the app's identity and credentials, for as long as the compromise lasts |
| T7 | Malicious insider with deploy rights | Ships code that does anything the app identity may do |
| T8 | Operator of the key service (root on the key host) | Can read key material in memory of the key service |
| T9 | Law-enforcement order addressed to OpenCash or Hetzner | Compels disclosure of what the addressee can technically produce |
| T10 | Integration partner (Mollie, aggregator, Congressus) | Already holds the data it processes; outside OpenCash's control |

### 3.2 Which option protects against whom

Legend: **Yes** = protected by design; **Org** = protected only by
organisational controls (separation of duties, audit, two-person rule);
**No** = not protected. Options are defined in section 4.

| Actor | A: full zero-knowledge | B: envelope encryption, separate key service | C: plain DB + RLS + access control | B + confidential computing |
|---|---|---|---|---|
| T1 admin dashboard | Yes | Yes | Yes (DB grants) | Yes |
| T2 DBA | Yes | Yes for encrypted fields; plaintext amounts, dates and ids are visible (D4) | **No** | Yes |
| T3 Hetzner, disk / backup | Yes | Yes | No (unless disk encryption, which Hetzner's hypervisor can still bypass in memory) | Yes |
| T3 Hetzner, live memory of app host | Partial (only data in flight to integrations) | **No** | No | Yes, within TEE limits (see 3.4) |
| T4 backup operator | Yes | As T2, if key-service backups are kept apart | No | Yes |
| T5 DB dump | Yes | As T2 | No | Yes |
| T6 app RCE | Partial: sees integration data in flight and anything a signed-in user decrypts while the attacker controls served code | **Partial:** reads tenants whose keys the app unwraps during the compromise; rate limits and audit alerts bound the damage | No | Partial (RCE inside the TEE is still RCE) |
| T7 malicious deployer | **No for a web app:** the server ships the JavaScript that holds the user's key | **Org** | Org | Partial: attestation shows which build runs, if customers or a key-release policy check it |
| T8 key-service operator | Yes | **Org** (must be a different person from T7) | n/a | Yes if the key service also runs in a TEE |
| T9 order to OpenCash | Yes for stored data | No: OpenCash can technically comply (the processor rules in section 7 apply) | No | No for OpenCash; resists an order to Hetzner |
| T10 integration partner | No | No | No | No |

### 3.3 The honest limit of server-side processing

If the server processes data (webhooks, bank import, reports, search), the
code running on that server sees plaintext. Whoever controls that code (T6,
T7) can read whatever passes through it. Zero-knowledge web apps do not
escape this for a different reason: the server also delivers the client
code, so a malicious deploy can ship JavaScript that exfiltrates the user's
key (this is a known property of browser-delivered end-to-end encryption;
Bitwarden and Proton reduce it with native and extension clients, which a
web-only bookkeeping app would not have). Mitigations exist, none removes
the limit:

- **Separation of duties:** the people who deploy the app (T7) are not the
  people who operate the key service (T8). Neither can read data alone; both
  together can. With one maintainer this separation does not exist, so it is
  a staffing decision (section 9, decision D2).
- **Two-person rule:** production deploys require a second approver
  (protected branch plus required review on the deploy workflow); OpenBao
  root-token generation needs a quorum of unseal-key holders (OpenBao's
  `generate-root` uses the unseal or recovery keys).
- **Reproducible builds plus signed deploys:** the binary is built in CI with
  a pinned toolchain (`rust-toolchain.toml`), signed (for example Sigstore
  `cosign`) with SLSA build provenance, and the host only runs a signed
  digest. Because OpenCash is AGPL, anyone can rebuild and compare digests.
  Without a TEE there is no remote attestation, so customers cannot verify
  which digest actually runs; they trust the published process
  ([reproducible-builds.org](https://reproducible-builds.org/),
  [SLSA](https://slsa.dev/), [Sigstore](https://www.sigstore.dev/)).
- **Audit:** OpenBao audit devices log every unwrap request (HMAC-ed by
  default). Alert on unwraps without a matching user session or scheduled
  integration run, and on bulk unwraps across tenants.
- **Confidential computing:** section 3.4.

### 3.4 Confidential computing on Hetzner

- **Hetzner Cloud:** no confidential VM product was found. The Hetzner Cloud
  FAQ does not mention SEV, SEV-SNP, TDX or memory encryption, and says
  nested virtualisation "is not possible on cloud server"
  ([Hetzner Cloud FAQ](https://docs.hetzner.com/cloud/servers/faq), read
  2026-12-14). No managed KMS or HSM product was found either; treat both as
  absent until Hetzner documents otherwise.
- **Hetzner dedicated (AX line, AMD EPYC):** EPYC Milan and newer CPUs
  support SEV-SNP, but it must be enabled in the BIOS and you run your own
  hypervisor and attestation stack. A third-party blog reports that the
  AX162 (EPYC 9454P) can be switched to SEV-SNP via a support ticket or
  remote console **(unverified, not a Hetzner product)**
  ([AMD SEV-SNP host setup guide](https://github.com/AMDEPYC/sev-certify/blob/main/docs/getting-started-user-guide-for-sev.md)).
- **EU alternatives with a product:** IONOS Cloud offers SEV-SNP confidential
  VMs in EU data centres
  ([IONOS docs](https://docs.ionos.com/cloud/compute-services/compute-engine/confidential-computing-vm/overview.md));
  OVHcloud offers a KMS with an HSM-backed tier
  ([OVHcloud KMS](https://www.ovhcloud.com/en-ie/identity-security/key-management-service/)).
- **Limits:** TEEs are not a perfect wall. BadRAM (2024) showed SEV-SNP
  attestation could be subverted by an attacker with physical access to
  memory modules until AMD shipped firmware mitigations
  ([badram.eu](https://badram.eu/)), and KVM SEV-SNP code keeps receiving
  CVEs. A TEE moves trust from Hetzner staff to AMD firmware and to your
  attestation policy.

Conclusion: confidential computing is not available as a Hetzner product
today. It is a later hardening step (decision D7), not a precondition.

## 4. Options

### Option A: true zero-knowledge / end-to-end

**How it works:** each user derives a key from a password (Argon2id) or a
passkey; a tenant key is wrapped to each member's key; the server stores only
ciphertext. Account recovery uses an organisation-held key, as Bitwarden's
"account recovery" does: the member's key is encrypted with the
organisation's public key and an admin of that organisation can reset it
([Bitwarden security whitepaper](https://bitwarden.com/help/bitwarden-security-white-paper/)).
Proton states it "cannot decrypt your keys without your password" and relies
on a recovery phrase or recovery file created in advance
([Proton, data recovery](https://proton.me/blog/data-recovery-end-to-end-encryption)).
Tresorit and Standard Notes follow the same client-side pattern
([Tresorit whitepaper](https://tresorit.com/resources/downloads/tresorit-encryption-whitepaper),
[Standard Notes encryption](https://standardnotes.com/help/security/encryption)).

**Integrations under A:**

| Integration | Works? | How, and what breaks |
|---|---|---|
| Mollie webhook | Partly | The server must hold the Mollie OAuth refresh token in usable form (it cannot be zero-knowledge). It fetches the payment and encrypts it to the tenant's public key (a write-only inbox). It cannot match the payment to an open invoice or post a journal entry; that happens in the browser at the next sign-in. Members see "unprocessed" payments until a treasurer logs in. |
| Mollie Connect tokens | No ZK possible | The refresh token never expires and must be usable by the server. |
| PSD2 sync | Partly | Same inbox pattern. The aggregator and the server both see transactions in plaintext at fetch time. Categorisation rules and matching run client-side. |
| Congressus sync | Partly | Member list arrives in plaintext, is sealed to the tenant key, merged in the browser. |
| Scheduled jobs (reminders, budget alerts, period closing) | **No** | Anything that reads the ledger without a user cannot run. |
| Reports (BTW, VPB, jaarrekening) | Client-side only | Computed in the browser (Rust compiled to WASM could reuse the rules engine). No server-generated PDFs, no scheduled report e-mails. |
| Search / filter | Client-side only | The browser downloads and decrypts the tenant's data, or the server holds blind indexes keyed by a client-held key. |
| Support | **No** | Support cannot look at a broken booking, even with consent, unless the customer shares a key. |

**What breaks besides integrations:** key loss equals data loss (section 7);
every board handover must move keys; multi-device and SSO login (OIDC per
tenant, `docs/ARCHITECTURE.md` 4.4) no longer authenticate access to data on
their own, because an OIDC login does not yield a decryption key; the rules
engine and reports move to the client. Protection against T7 is weak for a
web-only app (3.3).

### Option B: envelope encryption with a separate key service (recommended)

**How it works:**

- Each tenant gets data-encryption keys (DEKs, AES-256-GCM): one for the
  encrypted ledger fields (D4), one for documents, one for integration credentials, and one HMAC
  key for blind indexes.
- DEKs are stored wrapped in PostgreSQL. The wrapping key (KEK) for each
  tenant is a named key in the OpenBao Transit engine (`aes256-gcm96`) on
  separate hosts. The app sends a wrapped DEK to Transit and gets the
  plaintext DEK back, cached in memory for a short TTL.
- Every ciphertext carries an algorithm id and key version (crypto agility,
  `.claude/rules/post-quantum.md`), and binds tenant id, table, row id and
  column as associated data.
- The app identity in OpenBao has a policy that allows `transit/decrypt` and
  `transit/encrypt` on tenant keys and nothing else. The admin app has no
  OpenBao identity. OpenBao operators get policies for `sys/*` and key
  lifecycle (create, rotate, configure) but are denied `decrypt` on tenant
  keys; root-token generation needs a quorum of unseal-key custodians.
- Break-glass (section 6) issues a short-lived OpenBao token for one tenant
  only after the key service verifies the consent that tenant's bestuur
  signed (D5).

**Integrations under B:**

| Integration | How it works |
|---|---|
| Mollie webhook | The webhook job unwraps the tenant's credentials DEK, refreshes the access token if needed, fetches the payment, matches it to an open receivable, posts the entry with its text and person fields encrypted under the ledger DEK (amounts stay plaintext, D4). All server-side, no user present. |
| Mollie Connect OAuth | Refresh token stored encrypted under the credentials DEK. Rotation of the access token every hour is a server job. |
| PSD2 sync | Consent or requisition id and any tokens under the credentials DEK; the scheduled job pulls, categorises and matches server-side; re-consent prompts go to the treasurer. |
| Congressus sync | Bearer token under the credentials DEK; scheduled job upserts members and contribution data. |
| Scheduled jobs | Run with the app identity; each unwrap is logged with the job name and tenant. |
| Reports | Server-side with the rules engine; decrypted in memory per tenant. |
| Search / filter | Structural fields stay plaintext and indexable (amounts, dates, financial year, ledger account ids, commissie ids, status, tenant id). Exact-match lookups on encrypted values (IBAN, invoice number, member number) use blind indexes: an HMAC of the normalised value under the tenant's index key, optionally truncated so distinct values collide, the same technique as AWS "beacons" ([AWS Database Encryption SDK, beacons](https://docs.aws.amazon.com/database-encryption-sdk/latest/devguide/beacons.html); multi-tenant variant with a distinct beacon key per tenant: [searchable encryption for multitenant databases](https://docs.aws.amazon.com/database-encryption-sdk/latest/devguide/searchable-encryption-multitenant.html)). Free-text search on descriptions decrypts the tenant's rows in memory and filters; a student association books thousands of entries a year, not millions, so this is cheap **(volume estimate, to be measured)**. |
| Support | Break-glass only. |

**Optional zero-knowledge islands inside B:** a tenant may choose to seal
specific attachments or fields (for example declaration receipts with
medical details, or confidential board notes) to a tenant-held key using
hybrid HPKE (X25519 + ML-KEM-768). The server cannot read those, and they
are excluded from server search and reports. This keeps option A available
for data that does not feed integrations.

### Option C: plain database with RLS and strict access control

Tenant data is stored in plaintext. RLS, separate DB roles and an admin app
with metadata-only grants stop T1. It does nothing against T2, T3, T4 and
T5: a superuser, a leaked backup or a disk image reads everything. It fails
requirement 1 for anyone with DB access, and requirement 2 has nothing to
apply to at rest beyond disk encryption. Keep RLS as a second lock inside
option B; do not use C alone.

### Option D: other credible patterns

- **D1, member-unlocked tenant key plus delegated integration key:** a
  variant of A. The tenant key is unlocked by members; a second, limited
  "integration key pair" lets the server encrypt (write) new data for the
  tenant without reading old data, and optionally decrypt one narrow table
  (open receivables) for matching. Under scrutiny the narrow read key is a
  server-held key, so the data it covers is option B, and the rest has the
  costs of A. It is a credible future design for the "zero-knowledge
  islands" above, not for the ledger as a whole.
- **D2, field-level encryption with blind indexes:** a component of B,
  covered there. Blind indexes leak equality (two rows with the same IBAN
  have the same index) and frequency. Use them only on fields where exact
  match is needed, never on amounts.
- **D3, confidential computing with attestation-gated key release:** run the
  key service and the app in SEV-SNP VMs; the key service releases KEKs
  only to an app VM whose attested measurement matches a signed, reproducible
  build. This is the only pattern that constrains T7 and T3-memory by
  technology. It is not available as a Hetzner product (3.4), so it means a
  second EU provider or a self-run SEV-SNP stack on dedicated hardware.
- **D4, per-tenant database or schema:** stronger blast-radius isolation and
  easier crypto-shredding, but more operational load. Orthogonal to the
  choice between A and B.

## 5. Key management on Hetzner

### 5.1 Hetzner offers no managed KMS

No Hetzner KMS or HSM product was found in Hetzner's documentation on
2026-12-14 (searches of docs.hetzner.com and hetzner.com product pages).
OpenCash runs its own.

### 5.2 Choices

| Option | What it is | Admin without decrypt rights | PQ status | Fit |
|---|---|---|---|---|
| **OpenBao** (Linux Foundation fork of Vault, MPL-2.0) | Self-hosted on 3 separate Hetzner servers (Raft), Transit engine for wrap/unwrap | Policies deny `transit/decrypt` to operators; Shamir or HSM seal; quorum for root | v2.7.3 (2026-11-19): ML-DSA in Transit and PKI, PQ TLS listeners with `tls_key_exchange_preferences` including `X25519MLKEM768` ([OpenBao CHANGELOG](https://github.com/openbao/openbao/blob/main/CHANGELOG.md)). ML-KEM in Transit: the PQC roadmap says Transit "needs ML-KEM" ([OpenBao PQC RFC](https://openbao.org/community/rfcs/pqc/)); InfoQ reports ML-KEM in Transit in 2.7 ([InfoQ, 2026-11-06](https://infoq.com/news/2026/11/vault-fork-openbao-27)) but the changelog does not list it **(conflicting, treat as absent)** | **Recommended.** Licence fits an AGPL project; PKCS#11 seal available as a KMS plugin from 2.6.0 ([OpenBao PKCS#11 seal](https://openbao.org/docs/configuration/seal/pkcs11/)) |
| HashiCorp Vault | Same model | Same | Community v2.2.2 (latest tag on 2026-12-14). Transit ML-DSA (experimental in Enterprise 1.19), SLH-DSA in 1.20.1 ([HashiCorp blog](https://www.hashicorp.com/blog/nist-s-post-quantum-cryptography-standards-our-plans)) | Business Source License since 2023; HSM seal is Enterprise-only. No advantage here. |
| Network HSM: Nitrokey NetHSM | Open-source HSM made in Germany | HSM roles separate admin from operator | ML-KEM/ML-DSA "via software updates" later, no version or date ([Nitrokey NetHSM](https://www.nitrokey.com/node/414)) **(not shipped as far as found)** | Good as OpenBao seal backend later; needs colocation or a host with the device. |
| YubiHSM 2 | USB HSM | Same | No PQ found; Yubico's PQC beta is for YubiKey, not YubiHSM ([Yubico PQC beta](https://www.yubico.com/pqc-beta-program)) | Cheap seal backend; USB in a rented server is awkward. |
| EU cloud KMS/HSM (OVHcloud KMS, HSM tier) | Managed, outside Hetzner | Provider staff are another trusted party | Not checked | Possible seal backend for auto-unseal; adds a second provider and a network dependency. |

**Why the HSM's lack of PQ algorithms does not block requirement 2:** the
key hierarchy below is symmetric end to end (AES-256 KEKs wrapping AES-256
DEKs). Grover's algorithm only halves the effective key length, so AES-256
keeps a 128-bit margin (NIST treats AES-256 as fine post-quantum; see FIPS
197 and the hybrid guidance in NIST SP 800-227, vendored under
`docs/specs/nist-pqc/`). ML-KEM is needed only where a public key wraps a
secret: possible zero-knowledge islands (there is no tenant-held recovery
key, D8).
ML-DSA is needed for consent signatures and the audit log.

### 5.3 Keeping an admin role without decrypt rights

- **Three roles:** *platform admin* (dashboard, metadata DB role, no OpenBao
  identity); *key-service operator* (OpenBao `sys/*` and key lifecycle,
  denied `transit/decrypt` and `transit/export`, tenant keys created with
  `exportable=false`); *deployer* (CI pipeline and app hosts, no OpenBao
  login of their own).
- **Root is a quorum (decided 2026-12-15):** OpenBao is initialised with
  Shamir 2-of-3. Each share is encrypted to the OpenPGP key on a holder's
  hardware token (`pgp_keys`). The holders are the key-service operator, a
  bestuurslid of Stichting OpenHospi and a third trusted person; the
  deployer holds none. The root token is revoked after setup and
  regenerated only with a quorum, which is logged.
- **Unsealing and availability:** with a Shamir seal "each node must be
  unsealed with the required threshold of shares" after a restart
  ([OpenBao seal concepts](https://openbao.org/docs/concepts/seal/)). A
  3-node Raft cluster over the two Hetzner locations keeps serving while one
  node restarts. Raft needs a majority, so losing two nodes, or the location
  that holds two, stops the key service until one is back
  ([OpenBao integrated storage](https://openbao.org/docs/internals/integrated-storage/)).
  A written and rehearsed unseal runbook covers this (OWASP Secrets
  Management Cheat Sheet §2.9).
- **ASVS 5.0 level 3 deviations:** 13.3.1 asks "a hardware-backed solution
  such as an HSM" and 13.3.3 asks that "all cryptographic operations are
  performed using an isolated security module". Shamir is not
  hardware-backed and the app caches plaintext DEKs. `docs/ARCHITECTURE.md`
  section 6 records the rationale and the controls; #96 tracks the HSM route
  and Transit-direct encryption.
- **The residual hole:** a key-service operator with root on the OpenBao
  hosts can read process memory. Policies stop the operator through the API,
  not through the OS. Only TEEs or HSM-resident keys with non-exportable
  KEKs close that; with an HSM seal only the root key sits in the HSM, while
  Transit keys are still in OpenBao memory.

### 5.4 Post-quantum crypto in Rust (versions on crates.io, 2026-12-14)

| Crate | Version | Use | Note |
|---|---|---|---|
| `rustls` | 0.23.49 | TLS 1.3 to clients, OpenBao, PostgreSQL | `X25519MLKEM768` "is available when using the aws-lc-rs provider"; the `prefer-post-quantum` feature makes it top priority ([rustls manual, defaults](https://docs.rs/rustls/latest/rustls/manual/_05_defaults/index.html)) |
| `aws-lc-rs` | 1.20.0 | AES-256-GCM, ML-KEM (`kem::ML_KEM_768`), FIPS 140-3 module | ML-KEM is in the stable `kem` module in 1.20.0 (checked on docs.rs); FIPS certificate #4816 covers specific builds only ([rustls FIPS manual](https://docs.rs/rustls/latest/rustls/manual/_06_fips/index.html)) |
| `ml-kem` (RustCrypto) | 0.3.8 | Pure-Rust ML-KEM | README: "has never been independently audited! USE AT YOUR OWN RISK!" ([RustCrypto/KEMs](https://github.com/RustCrypto/KEMs/tree/master/ml-kem)) |
| `ml-dsa` (RustCrypto) | 0.1.3 | ML-DSA signatures | Early 0.1 line **(audit status not checked)** |
| `libcrux-ml-kem` | 0.0.13 | Formally verified ML-KEM (Cryspen) | 0.0.x API **(verification claims not re-checked)** |
| `hpke-rs` | 0.8.2 | HPKE, for possible zero-knowledge islands only (D8) | PQ HPKE is still a draft: `draft-ietf-hpke-pq-05` (X25519 + ML-KEM-768 among its KEMs) and X-Wing `draft-connolly-cfrg-xwing-kem-11` ([HPKE-PQ draft](https://www.ietf.org/ietf-ftp/internet-drafts/draft-ietf-hpke-pq-05.txt), [X-Wing](https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/)) |
| `aes-gcm` | 0.11.1 | Fallback AEAD | Prefer `aws-lc-rs` for one audited provider |
| `vaultrs` | 0.8.0 | OpenBao/Vault HTTP client | Works against OpenBao's Vault-compatible API **(compatibility with 2.7 not tested)** |

Recommendation: one crypto provider, `aws-lc-rs`, for AES-GCM, ML-KEM and
TLS; ML-DSA for consent and audit signatures through OpenBao Transit
(`ml-dsa-65`) so the signing key stays in the key service, if hybrid then
with ECDSA P-384, as `ARCHITECTURE.md` 4.2 records (the OWASP
Post-Quantum Cryptography Cheat Sheet deprecates Ed25519). Whether PostgreSQL negotiates
X25519MLKEM768 depends on the server's OpenSSL version and group settings
**(unverified for the PostgreSQL version OpenCash will run)**; whether the
Hetzner load balancer can is also unverified, so TLS terminates on our own
hosts.

### 5.5 Recommended key hierarchy

```mermaid
flowchart TB
  subgraph Custodians["Unseal custodians (people, not the deployer)"]
    S1["Shamir share 1..3\n(2-of-3 quorum)\non OpenPGP hardware tokens"]
  end
  subgraph KeyHosts["Key service: OpenBao cluster on 3 Hetzner servers in 2 locations\noperated by the key-service operator"]
    ROOT["OpenBao root key\n(sealed; HSM seal open, #96)"]
    KEK["Per-tenant KEK\ntransit key tenant-<id>\naes256-gcm96, exportable=false, rotated yearly"]
    SIG["Platform signing key\ntransit ml-dsa-65 (optionally + ECDSA P-384)\nconsent receipts, audit log"]
    POL["Policies:\napp = encrypt/decrypt tenant keys\noperator = sys/* , no decrypt\nbreak-glass = one tenant, TTL ≤ 72 h"]
  end
  subgraph App["App hosts (Laravel for Rust), deployer role"]
    CACHE["DEK cache in memory\nshort TTL, per tenant"]
  end
  subgraph PG["PostgreSQL (ciphertext + metadata)"]
    WDEK["Wrapped DEKs per tenant:\nledger, documents, credentials, index-HMAC"]
    DATA["Encrypted fields\nAES-256-GCM, AAD = tenant|table|row|column|alg|ver"]
    BIDX["Blind indexes\nHMAC-SHA-256 under index key"]
    META["Metadata tables\n(admin DB role: SELECT only here)"]
  end
  subgraph Tenant["Vereniging"]
    CONSENT["Two board members sign break-glass consent\n(passkey / WebAuthn)"]
  end
  S1 --> ROOT --> KEK
  ROOT --> SIG
  KEK -- unwrap on request --> CACHE
  WDEK -- sent for unwrap --> KEK
  CACHE --> DATA
  CACHE --> BIDX
  CONSENT -- verified by key service --> POL
  SIG -- signs --> CONSENT
```

## 6. Admin dashboard metadata and break-glass

### 6.1 Metadata without ledger access

The app writes counters and states into a separate `platform` schema; the
admin DB role has `SELECT` there and no privilege on any other schema
(already a rule in `.claude/rules/tenant-isolation-and-encryption.md`). The
schema holds only values that reveal nothing about bookkeeping content:

- tenant id, display name, KvK number, created and last-active dates, status
  (pending, active, rejected, suspended);
- counts: users, commissies, entries per month (a count, not amounts),
  attachment bytes;
- integration health per tenant: connected yes or no, last successful sync
  time, last error code (an enum such as `consent_expired`,
  `token_revoked`, `rate_limited`), never the payload or message body;
- job queue depth and failure counts per job type;
- break-glass sessions and their audit trail.

Logs and error reporting (Sentry or similar) never contain decrypted values;
error messages carry ids and codes only. A test asserts the admin role's
grants (`tenant-isolation-and-encryption.md`). Note that counts and
timestamps are themselves weak signals (activity of a vereniging); the owner
should accept that or reduce the dashboard to aggregates (decision D6).

### 6.2 Break-glass flow

1. **Request:** a support engineer opens a request in the admin app naming a
   tenant, a reason, a scope (read-only; whole ledger, one fiscal year, one
   commissie, or one document) and a duration.
2. **Consent (decided 2026-12-15):** the bestuursleden see the request in
   OpenCash and by e-mail. The app forms a consent record (tenant, scope,
   expiry, support engineer, request id), and each approver signs its hash
   with a fresh passkey (WebAuthn) assertion with user verification (ASVS
   5.0 7.5.3). Two bestuursleden approve by default, and always for the
   whole ledger (ASVS 5.0 2.3.5). One is enough for one document, one
   commissie or one boekjaar when the bestuur recorded that its statuten let
   one bestuurder act alone (BW 2:45 lid 2). A vereniging with one
   bestuurslid gives one approval and waits 24 hours, with a notice to its
   role address.
3. **Issuance:** a small consent broker on the key-service hosts verifies the
   signature and the record, then creates an OpenBao token with a policy for
   that one tenant's keys, `ttl` equal to the consent expiry (at most 72
   hours), and a use counter. The platform ML-DSA key
   signs a receipt. The admin app itself never holds tenant keys.
4. **Access:** the support engineer reads through a dedicated read-only
   support view in the main app, under the consent token. Every view is
   logged to an append-only, ML-DSA-signed audit log.
5. **Visibility:** the vereniging sees an access log (who, what, when) in its
   own settings. The bestuur and the kascommissie are notified.
6. **Expiry and revocation:** the token expires on its own; any board member
   can revoke it earlier; OpenBao revokes the token and the broker records
   the revocation.

Because the key service verifies a signature from a tenant passkey, the
admin app cannot fake consent. A malicious deployer (T7) can still bypass
this by changing app code (section 3.3).

## 7. Dutch and EU legal angle

- **AVG/GDPR art. 32:** the processor must take measures appropriate to the
  risk, including "the pseudonymisation and encryption of personal data"
  (32(1)(a)), ongoing confidentiality, integrity, availability and
  resilience (32(1)(b)), and "the ability to restore the availability and
  access to personal data in a timely manner" after an incident (32(1)(c))
  (Regulation (EU) 2016/679, vendored as `docs/specs/eur-lex/32016R0679.nl.xhtml`).
  Option B covers confidentiality and availability. Option A strengthens
  confidentiality and weakens 32(1)(c): a lost key cannot be restored by
  anyone.
- **Art. 28 processor role:** for member and personal data the vereniging is
  the controller and OpenCash the processor. Art. 28(3)(a) limits processing
  to "schriftelijke instructies van de verwerkingsverantwoordelijke"; a signed break-glass
  consent is such an instruction and should be referenced in the
  verwerkersovereenkomst. Art. 28(3)(b) requires confidentiality commitments
  from staff; 28(3)(h) requires making information available for audits. If
  Union or member-state law compels disclosure (T9), 28(3)(a) requires
  informing the controller first, "tenzij die wetgeving deze kennisgeving om
  gewichtige redenen van algemeen belang verbiedt". Hetzner states it accepts orders
  only from German (Falkenstein, Nuremberg) and Finnish (Helsinki) authorities
  ([Hetzner data protection FAQ](https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner)).
- **Justice demands (T9, decided 2026-12-15):** whoever receives a demand
  under Wetboek van Strafvordering art. 126nc to 126ni "neemt in het belang
  van het onderzoek geheimhouding in acht" (art. 126bb lid 5), so OpenCash
  does not tell the vereniging. Under Regulation (EU) 2023/1543 art. 5 lid 7
  the processor does tell the controller, unless the issuing authority asks
  it not to. Art. 126nh lid 1 lets the officier van justitie order help with
  decryption. Art. 126ni (90 days, extendable once by 90) and Regulation
  (EU) 2023/1543 art. 10 and 11 order data kept, so a per-tenant legal hold
  blocks deletion and key destruction. The policy is in
  `docs/ARCHITECTURE.md` 4.11 and 4.14. Read in BWBR0001903 at 2026-07-01
  and CELEX 32023R1543 on 2026-12-15; neither is vendored yet (#72).
- **Fiscal bewaarplicht:** AWR art. 52(4) requires administratieplichtigen
  (lichamen, so verenigingen) to keep the records for seven years; art. 52(5)
  allows conversion to another medium only if the data "gedurende de
  volledige bewaartijd beschikbaar zijn en binnen redelijke tijd leesbaar
  kunnen worden gemaakt"; art. 52(6) requires that the inspecteur can audit
  within a reasonable term. BW 2:10(3) puts the same seven-year duty on the
  board ("Het bestuur is verplicht ... gedurende zeven jaren te bewaren").
  (Both vendored under `docs/specs/wetten-overheid/`.)
- **What key loss means under zero-knowledge:** if every board member who
  held the tenant key leaves or forgets the password and no recovery key was
  stored, the administration is gone for OpenCash and for the vereniging.
  The board then cannot meet AWR 52 or BW 2:10, and the inspecteur can
  estimate the tax (the burden-of-proof consequences of failing art. 52 are
  outside this document; check with a tax adviser). Student association
  boards change every year, so every year carries a handover risk. Under
  option B a newly authorised board can always regain access, through the
  claim path of `docs/ARCHITECTURE.md` 4.3 (owner, 2026-12-15): approval by
  a current role holder, a sign-in through the vereniging's issuer in a
  group mapped to the board, or a domain proof; otherwise a person of the
  OpenCash team compares the applicant with the bestuurders the
  handelsregister names. OpenCash asks no KvK extract, and the KvK check
  alone never suffices, because the free provider names no bestuurders.
- **Exit and erasure:** under B, deleting a tenant's KEK crypto-shreds its
  encrypted fields, including in backups; plaintext amounts, dates and ids
  stay in a backup until it ages out. Decided 2026-12-15 (`docs/ARCHITECTURE.md`
  4.11): a vereniging that leaves gets 30 days read-only with download (90
  days when the KvK shows it dissolved, so the bewaarder of BW 2:24 can take
  the export); then OpenCash deletes the data and destroys the key. The
  bewaarplicht stays with the vereniging (BW 2:10 lid 3, AWR art. 52 lid 4),
  and OpenCash as processor deletes or returns at the end of the service
  (GDPR art. 28 lid 3 onder g). The key goes first, the backups age out
  within 35 days, and a legal hold stops both.

## 8. Recommendation

Adopt **option B** as the base design, with these parts:

1. Per-tenant DEKs (ledger, documents, credentials, index HMAC) in
   PostgreSQL, wrapped by per-tenant non-exportable Transit KEKs in OpenBao
   2.7.x on three separate Hetzner servers, TLS with X25519MLKEM768 between
   app and OpenBao.
2. Three roles with separate people where staffing allows: platform admin
   (metadata only), deployer, key-service operator. Shamir 2-of-3 unseal
   keys on hardware tokens, none held by the deployer.
3. Break-glass that the key service enforces through the signed
   consent of the tenant's bestuur; visible access log for the vereniging.
4. RLS, tenant-scoped queries and the metadata-only admin DB role as
   additional locks.
5. Signed, reproducible builds; required second reviewer on deploys; OpenBao
   audit log with alerts on unwraps without a session or job.

**Why:**

- It meets requirement 1 against the admin dashboard, DBAs, backups, disk
  access at Hetzner and database dumps by cryptography for every encrypted
  field (amounts, dates and ids stay plaintext, D4), and against operators
  by separation of duties.
- It meets requirement 2: storage is AES-256 end to end; asymmetric parts
  (consent receipts, audit log, TLS) use ML-DSA and ML-KEM hybrids. The
  passkey assertions under a consent are classical (ES256), the exception
  `docs/ARCHITECTURE.md` 4.2 records.
- It meets requirement 3: Mollie, PSD2 and Congressus jobs, reports and
  search run server-side with no user present.
- It keeps the vereniging able to meet its bewaarplicht after a board
  handover.
- Zero-knowledge would not protect against the actor the owner probably
  fears most (a malicious insider with deploy rights), because the web
  client is served by the same deployer.

**Residual risks to accept:**

- A person (or two colluding people) controlling app deploys and the key
  service can read data. Organisational controls only.
- Application RCE exposes tenants whose keys are unwrapped during the
  compromise. Audit alerts and short DEK cache TTLs limit the window.
- Hetzner or a party with hypervisor access can read app memory; no
  confidential computing product exists at Hetzner.
- Metadata leaks: row counts, sizes, timestamps, plaintext amounts and
  structural fields, and blind-index equality. A DBA or a leaked dump shows
  amounts per account and commissie, without names or descriptions.
- The key service stops when two of its three nodes are down, and every
  restarted node waits for two share holders.
- A legal order to OpenCash can be complied with technically.
- Integration partners (Mollie, the aggregator, Congressus) hold their own
  copies of the data.
- Several PQ components are young: RustCrypto `ml-kem` is unaudited, PQ HPKE
  is a draft, OpenBao Transit has no ML-KEM, PostgreSQL and load-balancer PQ
  TLS are unverified.

## 9. Decisions for the owner

| # | Decision | Recommended answer |
|---|---|---|
| D1 | Is zero-knowledge a hard requirement for the whole ledger? | No. Option B, with zero-knowledge possible per field or attachment later. |
| D2 | Who holds which role? The deployer and the key-service operator must be different people for the admin guarantee to hold against insiders. Who are the unseal custodians? | Decided 2026-12-15: three holders, the key-service operator, a bestuurslid of Stichting OpenHospi and a third trusted person; the deployer holds no share. Publish the role split. |
| D3 | Seal backend: Shamir now, HSM (Nitrokey NetHSM or an EU cloud HSM) later? | Decided 2026-12-15: Shamir 2-of-3, each share encrypted to a hardware OpenPGP token, on a 3-node Raft cluster over two locations. The ASVS 5.0 13.3.1 and 13.3.3 level 3 deviations are recorded; the HSM route and its cost are open (#96). |
| D4 | Which fields are encrypted, which stay plaintext for indexing? Are amounts encrypted? | Decided 2026-12-15: encrypted are descriptions and memo text, counterparty names, IBANs, every person field, documents and integration credentials. Blind indexes only on IBAN, invoice number and member number. Plaintext are amounts (`bigint` cents, so the database checks the balance), dates, financial year, account and commissie ids, status and tenant id. |
| D5 | Break-glass rules: who may approve (one or two board members), maximum duration, scopes, notification. | Decided 2026-12-15: two bestuursleden; one only for a narrow scope when the statuten let a bestuurder act alone (BW 2:45 lid 2); the whole ledger always two. A fresh passkey assertion over the consent hash, read-only, at most 72 hours, revocable by any bestuurslid, the bestuur and kascommissie notified. One bestuurslid: one approval plus 24 hours. |
| D6 | Admin dashboard detail: per-tenant counts and last-active dates, or only aggregates? | Per-tenant health and counts, no amounts; document it in the privacy statement. |
| D7 | Confidential computing: accept Hetzner without a TEE, or plan a move of app and key service to an EU provider with SEV-SNP (IONOS) for attestation-gated key release? | Accept for launch; revisit when Hetzner or the chosen provider offers SEV-SNP or TDX as a product. |
| D8 | Offer a tenant-held recovery key and sealed exports? | Decided 2026-12-15: no. Option B restores access for a new board and the export covers continuity; PQ HPKE (`draft-ietf-hpke-pq-05`) is not an RFC. |
| D9 | Law-enforcement policy: notify the vereniging unless prohibited, publish a yearly transparency report? | Decided 2026-12-15: check every demand first and give only what is compelled. No notice for a Dutch 126nc to 126ni demand (Sv 126bb lid 5); notice under Regulation (EU) 2023/1543 unless the authority asks otherwise; otherwise notice before processing. An ML-DSA-signed register, a legal hold, and a transparency report only after legal advice (`docs/ARCHITECTURE.md` 4.14). |
| D10 | Retention after a vereniging leaves: keep encrypted data for the remainder of seven years, or crypto-shred after a confirmed export? | Decided 2026-12-15: OpenCash keeps nothing. 30 days read-only with download (90 after dissolution), the board confirms it carries the bewaarplicht, then deletion and key destruction (`docs/ARCHITECTURE.md` 4.11). |

## Sources

- OpenCash: `docs/ARCHITECTURE.md` (4.1, 4.2, 5, 7),
  `.claude/rules/tenant-isolation-and-encryption.md`,
  `.claude/rules/post-quantum.md`, `docs/research/psd2-aggregators.md`.
- Laws (vendored): AWR art. 52 (`BWBR0002320_2026-10-01_0.xml`), BW Boek 2
  art. 10 (`BWBR0003045_2026-07-01_0.xml`), GDPR art. 28 and 32
  (`32016R0679.nl.xhtml`).
- NIST FIPS 203, FIPS 204, SP 800-227 (vendored under `docs/specs/nist-pqc/`).
- Mollie docs: webhooks, OAuth token generation (vendored cache, fetched
  2026-12-14). Congressus API v30 OpenAPI (vendored cache).
- PostgreSQL, Row Security Policies:
  <https://www.postgresql.org/docs/current/ddl-rowsecurity.html>
- OpenBao CHANGELOG (2.7.3, 2026-11-19):
  <https://github.com/openbao/openbao/blob/main/CHANGELOG.md>; PQC roadmap:
  <https://openbao.org/community/rfcs/pqc/>; PKCS#11 seal:
  <https://openbao.org/docs/configuration/seal/pkcs11/>; InfoQ on 2.7:
  <https://infoq.com/news/2026/11/vault-fork-openbao-27>
- HashiCorp, PQC plans:
  <https://www.hashicorp.com/blog/nist-s-post-quantum-cryptography-standards-our-plans>
- rustls manual (defaults, FIPS): <https://docs.rs/rustls/latest/rustls/manual/>
- RustCrypto ml-kem: <https://github.com/RustCrypto/KEMs/tree/master/ml-kem>
- crates.io API for versions (`ml-kem`, `ml-dsa`, `aws-lc-rs`, `rustls`,
  `hpke-rs`, `aes-gcm`, `libcrux-ml-kem`, `vaultrs`), read 2026-12-14.
- IETF drafts: <https://www.ietf.org/ietf-ftp/internet-drafts/draft-ietf-hpke-pq-05.txt>,
  <https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/>
- AWS Database Encryption SDK, beacons:
  <https://docs.aws.amazon.com/database-encryption-sdk/latest/devguide/beacons.html>
- Bitwarden security whitepaper:
  <https://bitwarden.com/help/bitwarden-security-white-paper/>
- Proton, data recovery and end-to-end encryption:
  <https://proton.me/blog/data-recovery-end-to-end-encryption>
- Tresorit encryption whitepaper:
  <https://tresorit.com/resources/downloads/tresorit-encryption-whitepaper>
- Standard Notes encryption: <https://standardnotes.com/help/security/encryption>
- Hetzner Cloud FAQ: <https://docs.hetzner.com/cloud/servers/faq>; Hetzner
  data protection: <https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner>
- AMD SEV-SNP host guide:
  <https://github.com/AMDEPYC/sev-certify/blob/main/docs/getting-started-user-guide-for-sev.md>;
  BadRAM: <https://badram.eu/>
- IONOS confidential VMs:
  <https://docs.ionos.com/cloud/compute-services/compute-engine/confidential-computing-vm/overview.md>;
  OVHcloud KMS: <https://www.ovhcloud.com/en-ie/identity-security/key-management-service/>
- Nitrokey NetHSM: <https://www.nitrokey.com/node/414>; Yubico PQC beta:
  <https://www.yubico.com/pqc-beta-program>
- Reproducible builds and supply chain: <https://reproducible-builds.org/>,
  <https://slsa.dev/>, <https://www.sigstore.dev/>
