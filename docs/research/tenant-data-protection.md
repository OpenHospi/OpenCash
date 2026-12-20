<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Tenant data protection: zero-knowledge or isolated envelope encryption (decision document)

Status: **decided 2026-12-14: option B (D1).** D2 to D5 and D8 to D10
decided 2026-12-15; D6 and D7 remain open. OpenBao runs on its own server,
apart from the app server, on a Hetzner private network, and unseals itself
(owner, 2026-12-15 and 2026-12-19, #367).

This file is the evidence behind the decision. `docs/ARCHITECTURE.md` 4.1
records it, with 4.2 for the cryptography, 4.11 for retention and exit,
4.14 for justice demands and section 6 for the ASVS deviations. Facts were
read from the cited sources on 2026-12-14. A claim marked
**(unverified)** could not be confirmed at a primary source; check it
before a design relies on it.

## 1. The question and the short answer

The owner's requirements:

1. Platform admins and operators must never be able to read a vereniging's
   bookkeeping.
2. Post-quantum safe: ML-KEM and ML-DSA where asymmetric crypto is used,
   AES-256 at rest.
3. The protection must not obstruct work that runs with no user present:
   Mollie webhooks and Mollie Connect OAuth tokens, the bank import,
   Congressus sync, scheduled jobs, reports (BTW, VPB, jaarrekening), and
   search and filtering in the app.

The question: is zero-knowledge (the server cannot decrypt without a key
the user holds) a hard requirement, or is technical isolation from admins
enough?

**Answer:** zero-knowledge is not a hard requirement. Option B (section 4)
is built: per-tenant data keys wrapped by a separate key service (OpenBao)
that the application runtime can use and the admin role cannot. The
OpenCash team has no path into a tenant's books; for support the
penningmeester shares their own screen (D5). Requirement 3 rules out full
zero-knowledge in practice, and the 7-year bewaarplicht plus the yearly
turnover of student boards makes key loss under zero-knowledge a legal
risk for the vereniging (section 7).

Option B does not, by cryptography alone, stop a person who controls both
the running application code and the key service; section 3 shows whom it
stops and what closes that gap.

## 2. Context from the architecture

- The integrations that run without a user (`docs/ARCHITECTURE.md`
  section 5):
  - **Mollie:** a webhook carries only an object id, and the receiver
    should "fetch the latest status and process it", so the server needs a
    usable credential at webhook time. Mollie Connect access tokens expire
    after 3600 seconds and "the refresh token does not expire" (Mollie docs
    `reference/webhooks.md`, `reference/oauth-generate-tokens.md`, vendored
    cache, fetched 2026-12-14).
  - **PSD2 aggregator:** scheduled pulls with a stored consent id; consent
    expires and needs a re-consent flow.
  - **Congressus:** API v30 uses HTTP bearer authentication (the
    `securitySchemes` of the vendored OpenAPI document), so a token per
    tenant is stored and used by a scheduled job.

Each needs the server to hold a secret it can use with no user present,
and to write ledger data (and, to match payments to open invoices, read
it) while nobody is signed in.

## 3. Threat model

### 3.1 Actors

| # | Actor | What they can do without extra controls |
|---|---|---|
| T1 | Platform admin (dashboard user) | Uses the admin app and its DB role |
| T2 | DBA or PostgreSQL superuser | Reads every table; superusers and roles with `BYPASSRLS` bypass RLS, and table owners bypass it unless `FORCE ROW LEVEL SECURITY` is set ([PostgreSQL docs, Row Security Policies](https://www.postgresql.org/docs/current/ddl-rowsecurity.html)) |
| T3 | Hetzner (staff, hypervisor, disk, legal process in DE or FI) | Physical and hypervisor access to disks and memory of cloud servers |
| T4 | Backup operator or leaked backup | Reads database and object-storage backups |
| T5 | Attacker with a DB dump | Offline access to all rows |
| T6 | Attacker with remote code execution in the app | Runs code with the app's identity for as long as the compromise lasts |
| T7 | Malicious insider with deploy rights | Ships code that does anything the app identity may do |
| T8 | Operator of the key service (root on the key host) | Can read key material in the key service's memory |
| T9 | Law-enforcement order to OpenCash or Hetzner | Compels what the addressee can technically produce |
| T10 | Integration partner (Mollie, aggregator, Congressus) | Already holds the data it processes |

### 3.2 Which option protects against whom

**Yes** is protected by design; **Org** only by organisational controls;
**No** is not protected. Section 4 defines the options.

| Actor | A: full zero-knowledge | B: envelope encryption, separate key service | C: plain DB + RLS | B + confidential computing |
|---|---|---|---|---|
| T1 admin dashboard | Yes | Yes | Yes (DB grants) | Yes |
| T2 DBA | Yes | Yes for encrypted fields; plaintext amounts, dates and ids are visible (D4) | **No** | Yes |
| T3 Hetzner, disk or backup | Yes | Yes | No | Yes |
| T3 Hetzner, live memory of app host | Partial | **No** | No | Yes, within TEE limits (3.4) |
| T4 backup operator | Yes | As T2, if key-service backups are kept apart | No | Yes |
| T5 DB dump | Yes | As T2 | No | Yes |
| T6 app RCE | Partial | **Partial:** tenants whose keys the app unwraps during the compromise; audit alerts bound the damage | No | Partial |
| T7 malicious deployer | **No for a web app:** the server ships the JavaScript that holds the user's key | **Org** | Org | Partial, if a key-release policy checks attestation |
| T8 key-service operator | Yes | **Org** (a different person from T7) | n/a | Yes if the key service also runs in a TEE |
| T9 order to OpenCash | Yes for stored data | No: OpenCash can technically comply (section 7) | No | No for OpenCash |
| T10 integration partner | No | No | No | No |

### 3.3 The limit of server-side processing

If the server processes data (webhooks, bank import, reports, search), the
code on that server sees plaintext, and whoever controls that code (T6, T7)
can read what passes through it. Zero-knowledge web apps do not escape
this: the server also delivers the client code, so a malicious deploy can
ship JavaScript that exfiltrates the user's key. Native and extension
clients reduce this; a web-only app has none. The mitigations:

- **Separation of duties:** the people who deploy the app (T7) are not the
  people who operate the key service (T8). With one maintainer this
  separation does not exist (D2).
- **Second approver:** production deploys need a second reviewer
  (protected branch and required review on the deploy workflow). OpenBao's
  `generate-root` needs the unseal or recovery keys.
- **Reproducible builds and signed deploys:** CI builds with a pinned
  toolchain, signs the binary (Sigstore `cosign`) with SLSA provenance, and
  the host runs only a signed digest. Without a TEE there is no remote
  attestation, so customers trust the published process
  ([reproducible-builds.org](https://reproducible-builds.org/),
  [SLSA](https://slsa.dev/), [Sigstore](https://www.sigstore.dev/)).
- **Audit:** OpenBao audit devices log every unwrap request (HMAC-ed by
  default). Alert on unwraps without a matching user session or scheduled
  run, and on bulk unwraps across tenants.

### 3.4 Confidential computing on Hetzner

- **Hetzner Cloud:** no confidential VM product. The Hetzner Cloud FAQ does
  not mention SEV, SEV-SNP, TDX or memory encryption, and says nested
  virtualisation "is not possible on cloud server"
  ([Hetzner Cloud FAQ](https://docs.hetzner.com/cloud/servers/faq), read
  2026-12-14). No managed KMS or HSM product either.
- **Hetzner dedicated (AX line):** EPYC Milan and newer support SEV-SNP
  with your own hypervisor and attestation stack; switching an AX162 to it
  is reported by a third party only **(unverified, not a Hetzner product)**
  ([AMD SEV-SNP host setup guide](https://github.com/AMDEPYC/sev-certify/blob/main/docs/getting-started-user-guide-for-sev.md)).
- **EU alternatives with a product:** IONOS Cloud offers SEV-SNP
  confidential VMs
  ([IONOS docs](https://docs.ionos.com/cloud/compute-services/compute-engine/confidential-computing-vm/overview.md));
  OVHcloud offers a KMS with an HSM-backed tier
  ([OVHcloud KMS](https://www.ovhcloud.com/en-ie/identity-security/key-management-service/)).
- **Limits:** BadRAM (2024) showed SEV-SNP attestation could be subverted
  by an attacker with physical access to memory modules until AMD shipped
  firmware mitigations ([badram.eu](https://badram.eu/)). A TEE moves trust
  from Hetzner staff to AMD firmware and to your attestation policy.

Confidential computing is not a Hetzner product today, so it is a later
hardening step (D7), not a precondition.

## 4. Options

### Option A: true zero-knowledge

Each user derives a key from a password or a passkey; a tenant key is
wrapped to each member's key; the server stores only ciphertext. Recovery
needs an organisation-held key, as in Bitwarden's account recovery
([Bitwarden security whitepaper](https://bitwarden.com/help/bitwarden-security-white-paper/)),
or a recovery phrase made in advance, as at Proton, which "cannot decrypt
your keys without your password"
([Proton, data recovery](https://proton.me/blog/data-recovery-end-to-end-encryption)).

The deciding facts against it:

- The Mollie refresh token never expires and must be usable by the
  server, so it cannot be zero-knowledge. Mollie, PSD2 and Congressus data
  could only land in a write-only inbox sealed to the tenant key, matched
  and booked in the browser at the next sign-in.
- Scheduled jobs that read the ledger cannot run. Reports and search move
  to the browser.
- Key loss is data loss (section 7). Every board handover must move keys,
  and an OIDC sign-in (`docs/ARCHITECTURE.md` 4.4) yields no decryption
  key.
- It gives weak protection against T7 for a web-only app (3.3).

### Option B: envelope encryption with a separate key service (chosen)

- Each tenant gets data-encryption keys (DEKs, AES-256-GCM): one for the
  encrypted ledger fields (D4), one for documents, one for integration
  credentials, and one HMAC key for blind indexes.
- DEKs are stored wrapped in PostgreSQL. The wrapping key (KEK) of each
  tenant is a named key in the OpenBao Transit engine (`aes256-gcm96`) on
  the OpenBao server. The app sends a wrapped DEK to Transit and gets the
  plaintext DEK back, cached in memory for a short TTL.
- Every ciphertext carries an algorithm id and key version
  (`.claude/rules/post-quantum.md`), and binds tenant id, table, row id and
  column as associated data.
- The app identity in OpenBao may `transit/encrypt` and `transit/decrypt`
  on tenant keys and nothing else. The admin app has no OpenBao identity.
  Operators get `sys/*` and key lifecycle, and are denied `decrypt` on
  tenant keys.
- No support access (D5).

Integrations under B:

| Integration | How it works |
|---|---|
| Mollie webhook and Connect | The job unwraps the credentials DEK, refreshes the hourly access token with the stored refresh token, fetches the payment, matches it and posts the entry with text and person fields under the ledger DEK (amounts plaintext, D4). |
| PSD2, Congressus, scheduled jobs, reports | Tokens and consent ids under the credentials DEK; jobs run with the app identity, each unwrap logged with the job name and tenant; reports run server-side, decrypted in memory per tenant. |
| Search and filter | Structural fields stay plaintext and indexable (amounts, dates, financial year, account and kostenplaats ids, status, tenant id). Exact-match lookups on encrypted values use blind indexes: an HMAC of the normalised value under the tenant's index key, the technique of AWS "beacons" ([AWS Database Encryption SDK, beacons](https://docs.aws.amazon.com/database-encryption-sdk/latest/devguide/beacons.html); per-tenant beacon keys: [searchable encryption for multitenant databases](https://docs.aws.amazon.com/database-encryption-sdk/latest/devguide/searchable-encryption-multitenant.html)). Blind indexes leak equality and frequency, so they sit only where exact match is needed, never on amounts. Free-text search decrypts the tenant's rows in memory; a student association books thousands of entries a year, so this is cheap **(volume estimate, to be measured)**. |
| Support | None: the penningmeester shares their own screen (D5). |

A tenant could later seal specific attachments or fields to a tenant-held
key with hybrid HPKE (X25519 + ML-KEM-768). The server could not read
those, and they would drop out of server search and reports. D8 decided
against a tenant-held key for now.

### Option C: plain database with RLS and access control

RLS, separate DB roles and a metadata-only admin app stop T1, and nothing
against T2 to T5: a superuser, a leaked backup or a disk image reads
everything. RLS stays as a second lock inside option B.

### Other patterns considered

- **Member-unlocked tenant key with a delegated integration key:** the
  narrow read key the server needs for matching is a server-held key, so
  the data it covers is option B and the rest carries the costs of A.
- **Confidential computing with attestation-gated key release:** the key
  service releases KEKs only to an app VM whose attested measurement
  matches a signed, reproducible build. It is the only pattern that
  constrains T7 and T3 memory by technology, and it needs a provider other
  than Hetzner or a self-run SEV-SNP stack (3.4, D7).
- **A database or schema per tenant:** a smaller blast radius and easier
  crypto-shredding, at more operational load; independent of A or B.

## 5. Key management on Hetzner

### 5.1 Hetzner offers no managed KMS

No Hetzner KMS or HSM product was found in Hetzner's documentation on
2026-12-14 (searches of docs.hetzner.com and hetzner.com product pages).
OpenCash runs its own.

### 5.2 Choices

| Option | PQ status | Verdict |
|---|---|---|
| **OpenBao** (Linux Foundation fork of Vault, MPL-2.0), self-hosted, Transit engine | v2.7.3 (2026-11-19): ML-DSA in Transit and PKI, PQ TLS listeners with `tls_key_exchange_preferences` including `X25519MLKEM768` ([OpenBao CHANGELOG](https://github.com/openbao/openbao/blob/main/CHANGELOG.md)). ML-KEM in Transit: the PQC roadmap says Transit "needs ML-KEM" ([OpenBao PQC RFC](https://openbao.org/community/rfcs/pqc/)); InfoQ reports it in 2.7 ([InfoQ, 2026-11-06](https://infoq.com/news/2026/11/vault-fork-openbao-27)) but the changelog does not list it **(conflicting, treat as absent)** | **Chosen.** Licence fits an MIT project; PKCS#11 seal available from 2.6.0 ([OpenBao PKCS#11 seal](https://openbao.org/docs/configuration/seal/pkcs11/)) |
| HashiCorp Vault | Community v2.2.2; Transit ML-DSA experimental in Enterprise ([HashiCorp blog](https://www.hashicorp.com/blog/nist-s-post-quantum-cryptography-standards-our-plans)) | Business Source License since 2023; HSM seal is Enterprise-only |
| Network or USB HSM, EU cloud KMS | Nitrokey NetHSM promises ML-KEM and ML-DSA "via software updates" with no date ([Nitrokey NetHSM](https://www.nitrokey.com/node/414)); no PQ for YubiHSM 2 ([Yubico PQC beta](https://www.yubico.com/pqc-beta-program)); OVHcloud KMS not checked | Possible seal backends; each needs colocation, USB in a rented server or a second provider |

An HSM without PQ algorithms does not block requirement 2: the key
hierarchy is symmetric end to end (AES-256 KEKs wrapping AES-256 DEKs).
Grover's algorithm only halves the effective key length, so AES-256 keeps
a 128-bit margin (FIPS 197 and NIST SP 800-227, vendored under
`docs/specs/nist-pqc/`). ML-KEM is needed only where a public key wraps a
secret; ML-DSA signs the audit log and the exports.

### 5.3 Keeping an admin role without decrypt rights

- **Three roles:** *platform admin* (dashboard, metadata DB role, no
  OpenBao identity); *key-service operator* (OpenBao `sys/*` and key
  lifecycle, denied `transit/decrypt` and `transit/export`, tenant keys
  created with `exportable=false`); *deployer* (CI and app hosts, no
  OpenBao login of their own).
- **Root:** the root token is revoked after setup and regenerated only
  with the unseal or recovery keys (`generate-root`), which is logged.
- **Unsealing (decided 2026-12-15):** OpenBao runs on one small server and
  unseals itself after a restart with a static key that exists on that
  server only
  ([OpenBao static seal](https://openbao.org/docs/configuration/seal/static/)).
  The owner alone has root there and keeps offline copies in two places. A
  daily encrypted snapshot goes to the backups; the unseal key never does.
- **ASVS 5.0 level 3 deviations:** 13.3.1 asks for "a hardware-backed
  solution such as an HSM" and 13.3.3 asks that "all cryptographic
  operations are performed using an isolated security module". A static key
  on the server is not hardware-backed, and the app caches plaintext DEKs.
  `docs/ARCHITECTURE.md` section 6 records the rationale and the controls.
  There is no HSM plan.
- **Residual risk:** whoever has root on the OpenBao server can read
  process memory and reach the keys. Policies stop an operator through the
  API, not through the OS. Only TEEs or HSM-resident non-exportable KEKs
  close that; with an HSM seal only the root key sits in the HSM.

### 5.4 Post-quantum crypto in Rust (versions on crates.io, 2026-12-14)

| Crate | Version | Use | Note |
|---|---|---|---|
| `rustls` | 0.23.49 | TLS 1.3 to clients, OpenBao, PostgreSQL | `X25519MLKEM768` "is available when using the aws-lc-rs provider"; `prefer-post-quantum` makes it top priority ([rustls manual, defaults](https://docs.rs/rustls/latest/rustls/manual/_05_defaults/index.html)) |
| `aws-lc-rs` | 1.20.0 | AES-256-GCM, ML-KEM (`kem::ML_KEM_768`) | ML-KEM is in the stable `kem` module; FIPS certificate #4816 covers specific builds only ([rustls FIPS manual](https://docs.rs/rustls/latest/rustls/manual/_06_fips/index.html)) |
| `ml-kem` (RustCrypto) | 0.3.8 | Pure-Rust ML-KEM | "has never been independently audited! USE AT YOUR OWN RISK!" ([RustCrypto/KEMs](https://github.com/RustCrypto/KEMs/tree/master/ml-kem)) |
| `hpke-rs` | 0.8.2 | HPKE, for sealed fields only (D8) | PQ HPKE is a draft: `draft-ietf-hpke-pq-05` and X-Wing `draft-connolly-cfrg-xwing-kem-11` ([HPKE-PQ draft](https://www.ietf.org/ietf-ftp/internet-drafts/draft-ietf-hpke-pq-05.txt), [X-Wing](https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/)) |
| `vaultrs` | 0.8.0 | OpenBao HTTP client | Vault-compatible API **(compatibility with 2.7 not tested)** |

One crypto provider, `aws-lc-rs`, for AES-GCM, ML-KEM and TLS. ML-DSA
signs the audit log and exports through OpenBao Transit (`ml-dsa-65`), so
the signing key stays in the key service; a hybrid pairs it with ECDSA
P-384, as `docs/ARCHITECTURE.md` 4.2 records (the OWASP Post-Quantum
Cryptography Cheat Sheet deprecates Ed25519). Whether PostgreSQL
negotiates X25519MLKEM768 depends on its OpenSSL version and `ssl_groups`
(`docs/research/hosting.md` section 2). TLS terminates on our own hosts,
never on a Hetzner load balancer.

### 5.5 Key hierarchy

```mermaid
flowchart TB
  accTitle: Who holds which OpenBao key
  subgraph Custodians["Unseal (automatic after a restart)"]
    S1["Static unseal key\non the OpenBao server only,\noffline copies with the owner"]
  end
  subgraph KeyHosts["Key service: OpenBao on its own Hetzner server\noperated by the key-service operator"]
    ROOT["OpenBao root key\n(static seal)"]
    KEK["Per-tenant KEK\ntransit key tenant-<id>\naes256-gcm96, exportable=false, rotated yearly"]
    SIG["Platform signing key\ntransit ml-dsa-65 (optionally + ECDSA P-384)\naudit log, exports"]
    POL["Policies:\napp = encrypt/decrypt tenant keys\noperator = sys/* , no decrypt"]
  end
  subgraph App["App server (Laravel for Rust), deployer role"]
    CACHE["DEK cache in memory\nshort TTL, per tenant"]
  end
  subgraph PG["PostgreSQL (ciphertext + metadata)"]
    WDEK["Wrapped DEKs per tenant:\nledger, documents, credentials, index-HMAC"]
    DATA["Encrypted fields\nAES-256-GCM, AAD = tenant|table|row|column|alg|ver"]
    BIDX["Blind indexes\nHMAC-SHA-256 under index key"]
    META["Metadata tables\n(admin DB role: SELECT only here)"]
  end
  S1 --> ROOT --> KEK
  ROOT --> SIG
  KEK -- unwrap on request --> CACHE
  WDEK -- sent for unwrap --> KEK
  CACHE --> DATA
  CACHE --> BIDX
```

## 6. Admin dashboard metadata

### 6.1 Metadata without ledger access

The app writes counters and states into a separate `platform` schema; the
admin DB role has `SELECT` there and no privilege on any other schema
(`.claude/rules/tenant-isolation-and-encryption.md`). The schema holds
only values that reveal nothing about bookkeeping content:

- tenant id, display name, KvK number, created and last-active dates,
  status (pending, active, rejected, suspended);
- counts: users, kostenplaatsen, entries per month (a count, not amounts),
  attachment bytes;
- integration health per tenant: connected or not, last successful sync,
  last error code (an enum such as `consent_expired`, `token_revoked`,
  `rate_limited`), never the payload or message body;
- job queue depth and failure counts per job type.

Logs and Sentry carry ids and codes only, never decrypted values. A test
asserts the admin role's grants. Counts and timestamps are weak signals of
a vereniging's activity; whether the dashboard shows them per tenant or
only as aggregates is D6.

## 7. Dutch and EU legal angle

- **AVG art. 32:** measures appropriate to the risk, including "the
  pseudonymisation and encryption of personal data" (32(1)(a)), and "the
  ability to restore the availability and access to personal data in a
  timely manner" (32(1)(c)) (Regulation (EU) 2016/679, vendored as
  `docs/specs/eur-lex/32016R0679.nl.xhtml`). Option B covers
  confidentiality and availability. Option A strengthens confidentiality
  and weakens 32(1)(c): nobody can restore a lost key.
- **Art. 28, processor:** for member and personal data the vereniging is
  the controller and OpenCash the processor, which processes only on
  written instructions (28(3)(a)). Hetzner accepts orders only from German
  and Finnish authorities
  ([Hetzner data protection FAQ](https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner)).
- **Justice demands (T9, D9):** a demand under Wetboek van Strafvordering
  art. 126nc to 126ni binds the receiver to secrecy (art. 126bb lid 5), and
  art. 126nh lid 1 lets the officier van justitie order help with
  decryption. Regulation (EU) 2023/1543 art. 5 lid 7 has the processor tell
  the controller unless the authority asks otherwise. Art. 126ni and
  Regulation (EU) 2023/1543 art. 10 and 11 order data kept, so a deletion
  checks first that no such order runs. Read in BWBR0001903 at 2026-07-01
  and CELEX 32023R1543 on 2026-12-15; neither is vendored yet (#72). The
  policy is `docs/ARCHITECTURE.md` 4.14.
- **Fiscal bewaarplicht:** AWR art. 52(4) requires administratieplichtigen
  to keep the records for seven years; art. 52(5) allows another medium
  only if the data "gedurende de volledige bewaartijd beschikbaar zijn en
  binnen redelijke tijd leesbaar kunnen worden gemaakt". BW 2:10(3) puts
  the same seven-year duty on the board ("Het bestuur is verplicht ...
  gedurende zeven jaren te bewaren"). Both vendored under
  `docs/specs/wetten-overheid/`.
- **Key loss under zero-knowledge:** if every board member who held the
  tenant key leaves or forgets it and no recovery key exists, the
  administration is gone. The board then cannot meet AWR 52 or BW 2:10,
  and the inspecteur can estimate the tax. Student boards change every
  year, so every year carries this risk. Under option B a newly authorised
  board regains access through the claim path of `docs/ARCHITECTURE.md`
  4.3.
- **Exit and erasure (D10):** under B, destroying a tenant's KEK
  crypto-shreds its encrypted fields, backups included; plaintext amounts,
  dates and ids stay in a backup until it ages out within 35 days. The
  bewaarplicht stays with the vereniging (BW 2:10 lid 3, AWR art. 52 lid
  4), and OpenCash as processor deletes or returns at the end of the
  service (GDPR art. 28 lid 3 onder g). `docs/ARCHITECTURE.md` 4.11 holds
  the periods.

## 8. Recommendation

Option B as described in section 4, with OpenBao 2.7.x on its own Hetzner
server reached over TLS with X25519MLKEM768, the three roles of 5.3, RLS
and the metadata-only admin DB role as additional locks, and signed,
reproducible builds with a second reviewer on deploys and audit alerts on
unwraps without a session or job.

Residual risks to accept:

- Whoever has root on the OpenBao server can reach the keys, and with the
  database or the backups read data. Today that is the owner alone (D2).
- Application RCE exposes tenants whose keys are unwrapped during the
  compromise; audit alerts and short DEK cache TTLs limit the window.
- Hetzner or a party with hypervisor access can read app memory; Hetzner
  has no confidential computing product.
- Metadata leaks: row counts, sizes, timestamps, plaintext amounts and
  structural fields, and blind-index equality. A DBA or a leaked dump shows
  amounts per account and kostenplaats, without names or descriptions.
- One OpenBao server is a single point of failure: while it is down, the
  app reads and writes no encrypted field.
- A legal order to OpenCash can be complied with technically.
- Integration partners hold their own copies of the data.
- Several PQ components are young: RustCrypto `ml-kem` is unaudited, PQ
  HPKE is a draft, OpenBao Transit has no ML-KEM, and post-quantum TLS on
  PostgreSQL and the load balancer is unverified.

## 9. Decisions for the owner

| # | Decision | Answer |
|---|---|---|
| D1 | Is zero-knowledge a hard requirement for the whole ledger? | Decided 2026-12-14: no. Option B. |
| D2 | Who holds which role, and who are the unseal custodians? The deployer and the key-service operator must be different people for the admin guarantee to hold against insiders. | Decided 2026-12-15: for now only the owner has root on the OpenBao server and keeps offline copies of the unseal key in two places. Encryption gives no guarantee against that person. |
| D3 | Seal backend: Shamir, a static key, or an HSM? | Decided 2026-12-15: one small OpenBao server with a static key on that server only; no Shamir, no cluster, no HSM plan. The unseal key never goes into a backup. Recorded as a deviation from ASVS 5.0 13.3.1 and 13.3.3 at level 3. |
| D4 | Which fields are encrypted, which stay plaintext? Are amounts encrypted? | Decided 2026-12-15: encrypted are descriptions and memo text, counterparty names, IBANs, every person field, documents and integration credentials. Blind indexes only on IBAN, invoice number and member number. Plaintext are amounts (`bigint` cents, so the database checks the balance), dates, financial year, account and kostenplaats ids, status and tenant id. |
| D5 | Support access to a tenant's books? | Decided 2026-12-15: none. The OpenCash team has no path into a tenant's bookkeeping; for support the penningmeester shares their own screen. |
| D6 | Admin dashboard detail: per-tenant counts and last-active dates, or only aggregates? | Open. Recommended: per-tenant health and counts, no amounts, named in the privacy statement. |
| D7 | Confidential computing: accept Hetzner without a TEE, or plan a move to an EU provider with SEV-SNP (IONOS) for attestation-gated key release? | Open. Recommended: accept for launch; revisit when Hetzner or another provider offers SEV-SNP or TDX as a product. |
| D8 | Offer a tenant-held recovery key and sealed exports? | Decided 2026-12-15: no. Option B restores access for a new board and the export covers continuity; PQ HPKE (`draft-ietf-hpke-pq-05`) is not an RFC. |
| D9 | Law-enforcement policy? | Decided 2026-12-15: check every demand first and give only what is compelled; notice rules as in section 7; a one-page procedure for the bestuur of the stichting, nothing in the software, a transparency report only after legal advice (`docs/ARCHITECTURE.md` 4.14). |
| D10 | Retention after a vereniging leaves? | Decided 2026-12-15: OpenCash keeps nothing. A read-only period with download, the board confirms it carries the bewaarplicht, then deletion and key destruction (`docs/ARCHITECTURE.md` 4.11). |

## Sources

The web sources are linked where they are used. The vendored ones:

- Laws: AWR art. 52 (`BWBR0002320_2026-10-01_0.xml`), BW Boek 2 art. 10
  (`BWBR0003045_2026-07-01_0.xml`), GDPR art. 28 and 32
  (`32016R0679.nl.xhtml`). Read, not vendored: Wetboek van Strafvordering
  (BWBR0001903), Regulation (EU) 2023/1543.
- NIST FIPS 197, FIPS 203, FIPS 204, SP 800-227 (`docs/specs/nist-pqc/`).
- Mollie docs: webhooks, OAuth token generation (vendored cache, fetched
  2026-12-14). Congressus API v30 OpenAPI (vendored cache).
- OpenBao docs (`docs/specs/openbao-docs/`): seals (static, PKCS#11),
  policies, audit devices, `operator generate-root`, `token create`, the
  PQC RFC.
- Crate versions in 5.4: crates.io, read 2026-12-14.
