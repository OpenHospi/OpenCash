<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Hosting OpenCash: UpCloud, Hetzner, one.com and an EU market scan

**Decision (owner, 2026-12-16): stay on Hetzner and run PostgreSQL 18 on our own server.** A managed PostgreSQL cannot be set to X25519MLKEM768 on the database connection, and Hetzner gives two countries for the backups.

Researched 2026-12-16 from the providers' own pages. Prices are in euros per
month, excluding VAT, unless a line says otherwise. Every claim carries its
source URL. "Unverified" means the official pages did not settle it.

## 0. What OpenCash needs (from the repository)

- `.claude/memory/hosting-hetzner-eu.md`: Hetzner (EU) is the decided host; no
  service outside the EU receives tenant data.
- `.claude/memory/backups-two-hetzner-locations.md`: encrypted backups, a
  short-lived copy on the server's disk in Falkenstein and the only off-host
  copy in Nuremberg Object Storage (owner, 2026-12-17); backups age out within
  35 days; a monthly restore test.
- `.claude/memory/openbao-single-server.md`: one OpenBao instance with its
  static unseal key on its server only; on the app's server, also after
  go-live, until the owner moves it to its own (owner, 2026-12-17, 2026-12-19).
- `.claude/memory/post-quantum-required.md`: TLS 1.3 with X25519MLKEM768.
  `docs/ARCHITECTURE.md` (4.1): terminate TLS ourselves, never on a load
  balancer without PQ; "still to be verified for the Hetzner LB".
- `.claude/memory/no-unencrypted-db-traffic.md`: `sslmode=verify-full` with a
  root certificate on every database connection.
- `docs/ARCHITECTURE.md` (row-level security): the app owns its tables with
  `FORCE ROW LEVEL SECURITY`; a connection as superuser or with `BYPASSRLS` is
  refused (`src/config/database.rs`). `database/roles.sql` creates `opencash`
  and `opencash_admin` as `LOGIN NOSUPERUSER NOBYPASSRLS` and says "Run once
  per PostgreSQL server by a superuser". The migrations use no
  superuser-only feature (no `CREATE EXTENSION`, event trigger or
  `ALTER SYSTEM`; checked with grep over `database/` and `src/`).
- The sub-processor list in `docs/ARCHITECTURE.md` (4.13) names Hetzner
  Online GmbH with Hetzner Finland Oy. Moving or adding a host changes that
  list and the verwerkersovereenkomst, with 14 days' notice to the
  verenigingen (4.13).

## 1. UpCloud

### 1.1 Company and jurisdiction

| Claim | Source |
|---|---|
| UpCloud Oy, Finnish limited liability company, Business ID 2431560-5, Aleksanterinkatu 15 B, Helsinki | https://upcloud.com/terms-of-service/ (1.1) |
| Founded 2011, headquartered in Helsinki; 16 data centres | https://upcloud.com/about/ |
| "Founded and registered in Finland, UpCloud is European-owned ... free from the reach of U.S. jurisdictions" (UpCloud's own claim) | https://upcloud.com/solutions/european-cloud/ |
| EU Access Management Policy: "only EU-based employees have privileged full remote access to operating systems within our EU data centres" | https://upcloud.com/solutions/european-cloud/ |
| Wholly owned subsidiaries outside the EU: UpCloud USA Inc. (US), UpCloud UK Ltd, UpCloud Asia Pte. Ltd, UpCloud Asia Pacific Pty Ltd; used only for customers who deploy in those regions | https://upcloud.com/terms-of-service/ (DPA Appendix 1) |
| EU/EEA data centres "are operated directly by UpCloud Oy, and no subprocessors will be utilised"; the only other listed sub-processor is Bunnyway (Slovenia), for Edge products | https://upcloud.com/terms-of-service/ (DPA Appendix 1) |
| Governing law Finland, arbitration in Helsinki | https://upcloud.com/terms-of-service/ (31.1) |
| Disclosure to authorities only "where compelled to do so by law or an order of Governmental Authority", with notice unless prohibited | https://upcloud.com/terms-of-service/ (17.4, DPA 5.3) |

Ownership. UpCloud calls itself European-owned. Public investor lists name
Finnish and Nordic investors (Inventure, Tesi, Connected Capital,
MaasInvest), but no official page gives the shareholder breakdown
(https://www.preqin.com/data/profile/asset/upcloud-ltd/216946,
https://news.cision.com/upcloud/r/upcloud-secures-18-million-euro-funding-boost,c3012057).
Unverified: the current cap table.

CLOUD Act. The parent is Finnish, but it owns UpCloud USA Inc. Whether a US
court can compel a US subsidiary to produce data its EU parent holds is a
legal question the official pages do not answer; UpCloud's "free from the
reach of U.S. jurisdictions" is a marketing claim. Hetzner has the same
shape (it sells servers in Ashburn and Hillsboro,
https://www.hetzner.com/cloud/regular-performance/). Neither is a US
company. Not verified by a lawyer.

### 1.2 Certifications and DPA

| Claim | Source |
|---|---|
| ISO/IEC 27001:2022, certificate 13851-03 by Kiwa, issued 2026-09-14, valid to 2029-10-20; scope: the UpCloud cloud service; "Data centers are not in the scope" (co-location) | https://upcloud.com/media/upcloud_iso27001_2026.pdf |
| CISPE Code of Conduct; PiTuKri audit (Finnish authorities' cloud criteria) | https://upcloud.com/compliance-and-security/ |
| The colocation operators hold their own ISO 27001/SOC 2 (Digital Realty in Amsterdam, Frankfurt, Copenhagen, Madrid; Equinix HE6 for FI-HEL1; Telia for FI-HEL2, with Katakri) | https://upcloud.com/data-centers/ |
| DPA is part of the Terms of Service, takes precedence over them; terms effective 10.12.2026 | https://upcloud.com/terms-of-service/ (3.1, 3.2) |
| DPA: 30 days' notice of sub-processor changes with a right to object and terminate | https://upcloud.com/terms-of-service/ (DPA 9.3) |
| DPA: data stays in the chosen data centre; backup locations are in the service descriptions | https://upcloud.com/terms-of-service/ (DPA 10.1) |
| DPA: breach notice "without undue delay" (no fixed hours); one audit per 12 months at customer's cost | https://upcloud.com/terms-of-service/ (DPA 11, 12) |
| Liability for a DPA breach capped at twice six months' fees | https://upcloud.com/terms-of-service/ (19.2) |
| Prices may rise with 30 days' notice | https://upcloud.com/terms-of-service/ (10.4) |

Compared with our verwerkersovereenkomst: UpCloud gives 30 days' notice of a
new sub-processor (Hetzner gives 14, `docs/ARCHITECTURE.md` 4.13), so our own
14-day promise to the verenigingen holds.

### 1.3 Locations

EU/EEA: FI-HEL1, FI-HEL2 (Helsinki), SE-STO1, SE-PIT1 (and SE-STO2 coming),
NO-SVG1, DK-CPH1, NL-AMS1, DE-FRA1, PL-WAW1, ES-MAD1
(https://upcloud.com/data-centers/,
https://upcloud.com/terms-of-service/ DPA Appendix 1). Status page lists the
same regions (https://status.upcloud.com/).

Two separate EU locations: yes. Amsterdam (NL-AMS1, Digital Realty) for the
servers and Helsinki (FI-HEL2, Telia) or Frankfurt for the backups. Object
Storage runs in four EU regions: EUROPE-1 = FI-HEL2, EUROPE-2 = DE-FRA1,
EUROPE-3 = SE-STO1, EUROPE-4 = DK-CPH1, each reachable over SDN from every
EU zone
(https://upcloud.com/docs/products/managed-object-storage/availability/).
Managed PostgreSQL in Amsterdam keeps its own backups in Frankfurt
automatically; a database in Frankfurt or Helsinki keeps them in FI-HEL2
(https://upcloud.com/docs/products/managed-postgresql/backups/).

### 1.4 Products and prices (pricing page "updated 24/10/2026")

All from https://upcloud.com/pricing/ unless noted. UpCloud replaced its
General Purpose and Developer plans: both are listed under "Discontinued
Cloud Server plans no longer available for deployment". The current tiers
are Starter, Premium and Cloud Native.

Cloud Servers, Starter (previous-gen AMD, Standard SSD, 99.99% SLA, IPv4
included, billed at most 28 days a month):

| RAM | vCPU | Disk | Price |
|---|---|---|---|
| 1 GB | 1 | 10 GB | €3 (max 5 concurrent per customer) |
| 2 GB | 1 | 20 GB | €6 |
| 2 GB | 2 | 30 GB | €8 |
| 4 GB | 1 | 30 GB | €10 |
| 4 GB | 2 | 30 GB | €12 |
| 8 GB | 2 | 40 GB | €18 |
| 8 GB | 4 | 40 GB | €20 |
| 16 GB | 4 | 50 GB | €28 |

Premium (MaxIOPS storage, 99.999% SLA, 1000 Mbps, IPv4 included): 1 GB/1
vCPU/25 GB €5; 2 GB/1/25 GB €12; 2 GB/2/50 GB €16; 4 GB/2/50 GB €26; 8 GB/2/100
GB €38; 8 GB/4/100 GB €52; 16 GB/4/150 GB €92.

Cloud Native (compute only, storage billed separately, no charge while
stopped): 4 GB/1 €12; 4 GB/2 €15; 8 GB/2 €24; 8 GB/4 €32.

Traffic: zero-cost egress under a Fair Transfer Policy; the included public
egress per plan is 0.5 to 2.5 TiB for Starter, 0.5 to 23 TiB for Premium,
pooled across the account; private network transfer is free
(https://upcloud.com/docs/products/networking/network-transfer/).

IPv4 and IPv6: one IPv4 included per server, extra IPv4 or floating IP
€3.47, public IPv6 €0.00 (https://upcloud.com/pricing/).

Shared or dedicated vCPU: not stated for Starter or Premium on the pricing
page. Unverified.

Managed Databases for PostgreSQL:

| Plan | RAM | vCPU | PITR days | Price |
|---|---|---|---|---|
| Developer (1 node only) | 1 GB | 1 | 3 | €9 |
| Developer | 2 GB | 1 | 3 | €14 |
| Developer | 4 GB | 1 | 3 | €24 |
| Standard | 8 GB | 2 | 15 | €60 |
| Standard | 16 GB | 4 | 15 | €140 |

HA (Standard and High Memory only): second node -10%, third node -30% of the
plan price. Extra storage €0.04/GB (Developer, Standard tier) or €0.10/GB
MaxIOPS. Extended 31-day retention €9 to €299 by size. All from
https://upcloud.com/pricing/; plan identifiers and storage ranges at
https://upcloud.com/docs/products/managed-postgresql/configurations/.

- PostgreSQL 18: offered. The extensions page says "supports the following
  extensions on PostgreSQL 15 to 18", with `pg_stat_plans` "PostgreSQL 18
  only" (https://upcloud.com/docs/products/managed-postgresql/supported-extensions/).
  The API reference example lists PG 18 with `"state": "preview"` and PG 17
  "available" (https://developers.upcloud.com/1.3/16-managed-database/,
  "Versions"); that is an example payload, so whether 18 is GA today is
  unverified. Major upgrades are opt-in
  (https://upcloud.com/docs/products/managed-postgresql/maintenance/).
- Own roles without BYPASSRLS: yes, as far as the docs go. The main user
  `upadmin` "can create users and databases, grant access to other users
  ... It isn't a superuser." Users can be created "with SQL (`CREATE ROLE …
  LOGIN`)" (https://upcloud.com/docs/products/managed-postgresql/users-and-permissions/).
  Because `upadmin` is not a superuser, PostgreSQL does not let it hand out
  `BYPASSRLS` it lacks, so `CREATE ROLE opencash LOGIN NOSUPERUSER
  NOBYPASSRLS` works and our refusal check in `src/config/database.rs` passes.
  Two caveats: `upadmin` "has the access of every user created ... by upadmin
  itself", so whoever holds the `upadmin` password can act as `opencash`
  (the same trust as root on a self-run server); and UpCloud operates the
  real superuser. `database/roles.sql` says "by a superuser"; on UpCloud it
  runs as `upadmin`. Whether `upadmin` holds `BYPASSRLS` itself is not
  documented: unverified, check `\du` in a trial.
- `verify-full`: possible in principle. "Every customer main account has a
  private Certificate Authority (CA) ... Managed Database service types, such
  as PostgreSQL, use it for external connections. To access these services,
  you must download and configure the certificate", `GET
  /1.3/database/certificate`
  (https://developers.upcloud.com/1.3/16-managed-database/). The documented
  connection strings use `sslmode=require`. That the server certificate
  carries the `*.db.upclouddatabases.com` hostname (needed for
  `verify-full`), and which TLS groups the server offers (X25519MLKEM768 or
  only classical), are unverified. The TLS and encryption pages cover only
  encryption at rest (LUKS2 AES-XTS, backups AES-256-CTR with per-service RSA
  3072 key-wrapping,
  https://upcloud.com/docs/products/managed-postgresql/encryption/).
- Private network: "By default, a private connection is enabled", limited to
  attached Cloud Servers
  (https://upcloud.com/docs/products/managed-postgresql/connecting/).
- Backups and PITR: full backup daily, WAL every 5 minutes, PITR to any point
  in retention; restore creates a new service, and through the API it can
  restore into another location
  (https://upcloud.com/docs/products/managed-postgresql/backups/).
  HA failover is automatic on 2- or 3-node plans
  (https://upcloud.com/docs/products/managed-postgresql/high-availability/).

Object Storage: €5/month per 250 GB, +€5 per further 250 GB, no transfer
fees (https://upcloud.com/pricing/); regions in 1.3 above.

Backups and snapshots of servers: Simple Backups +10% (daily, 1 day), +20%
(7 days), +40% (4 weeks), +60% (1 year) of the plan price; on-demand
€0.056/GB (https://upcloud.com/pricing/). "All backups are stored in the
same data centre as the origin Cloud Server"
(https://upcloud.com/docs/products/block-storage/backups/), so server
backups do not give the second location; Object Storage in another region
does.

Private networking: SDN Private Network €0, SDN Router €0, private transfer
free (https://upcloud.com/pricing/).

Firewall: €0 (https://upcloud.com/pricing/). The public firewall is
stateless (one ruleset per server, up to 1000 rules); the SDN firewall is
stateful, IPv4 only
(https://upcloud.com/docs/products/networking/firewall/).

Managed Load Balancer: Essentials €0 (1 node, 1000 sessions), Development €10,
Production S €30 (2 nodes) (https://upcloud.com/pricing/). Modes: "When load
balancer operating in tcp mode it acts as a layer 4 proxy. In http mode it
acts as a layer 7 proxy", with frontend and backend TLS configs
(https://developers.upcloud.com/1.3/17-managed-loadbalancer/). TCP mode
passes our TLS through to rustls. Which TLS groups the HTTP mode offers is
not documented: unverified. Dynamic certificates come from ZeroSSL/Sectigo
(https://upcloud.com/docs/products/managed-load-balancer/ssl-certificates/).
A third-party scan (not UpCloud) saw api.upcloud.com negotiate classical
X25519 (https://apitracker.io/post-quantum/upcloud); that host is not a load
balancer.

### 1.5 Reliability and support

- SLA: credits of 50 times the fee for the interrupted item's downtime over 5
  minutes, capped at 30 days' fees per incident and 2.5 months per year; it
  excludes the API and Control Panel
  (https://upcloud.com/terms-of-service/, SLA). Pricing pages state 99.99%
  for Starter and 99.999% for Premium and Managed Databases.
- Support: "24/7 in-house user support"
  (https://upcloud.com/about/).
- Status page shows all systems operational; history for 2 to 16 December
  2026 holds two network maintenances in DE-FRA1, one an emergency
  (https://status.upcloud.com/). A longer outage history was not visible;
  unverified.
- Exit: 30-day transitional period after notice, extendable to 6 months
  (EU Data Act) (https://upcloud.com/terms-of-service/ 24).

## 2. Hetzner Cloud

### 2.1 Company and jurisdiction

- Hetzner Online GmbH, Industriestr. 25, 91710 Gunzenhausen, Germany, HRB
  6089 Ansbach (https://www.hetzner.com/legal/legal-notice/).
- ISO/IEC 27001:2022 for Hetzner Online GmbH and Hetzner Finland Oy; scope
  "the infrastructure, operation and customer support of the data center
  parks in all three locations: Nuremberg, Falkenstein, and Helsinki"
  (https://www.hetzner.com/unternehmen/zertifizierung/). Hetzner owns its
  data centres; UpCloud's certificate excludes its co-location sites.
- Cloud locations Germany, Finland, Singapore and the USA
  (https://www.hetzner.com/cloud/). CLOUD Act: see 1.1, same shape.
- The DPA is already in our records (`docs/ARCHITECTURE.md` 4.13, Hetzner
  verwerkersovereenkomst v1.1, 14 days' notice of new sub-processors).

### 2.2 Prices (current, per location, IPv4 included)

Hetzner's price list now differs by location: Helsinki (HEL1) is cheaper
than Nuremberg (NBG1) and Falkenstein (FSN1). Pages say "Price incl. IPv4".

Regular Performance (shared AMD vCPU, 20 TB traffic in the EU)
(https://www.hetzner.com/cloud/regular-performance/):

| Plan | vCPU | RAM | Disk | HEL1 | NBG1 / FSN1 |
|---|---|---|---|---|---|
| CPX02 | 1 | 1 GB | 20 GB | €5.49 | €6.49 |
| CPX12 | 1 | 2 GB | 40 GB | €9.99 | €11.99 |
| CPX22 | 2 | 4 GB | 80 GB | €16.99 | €19.99 (NBG1 only) |
| CPX32 | 4 | 8 GB | 160 GB | €30.49 | €35.99 |
| CPX42 | 8 | 16 GB | 320 GB | €59.49 | €69.99 |

Cost-Optimized (CX, shared Intel/AMD, and CAX Arm): CX23 2/4 GB/40 GB €5.99,
CX33 4/8 GB €8.99, CAX11 2/4 GB €6.49, all NBG1 and HEL1; marked "not
available" (https://www.hetzner.com/cloud/cost-optimized/,
https://www.hetzner.com/cloud/ says "Currently not available").

General Purpose (dedicated AMD vCPU): CCX13 2/8 GB/80 GB €36.99 HEL1, €43.49
NBG1; CCX23 4/16 GB €73.49 HEL1
(https://www.hetzner.com/cloud/general-purpose/).

The static HTML of every plan page also carries "This product is currently
unavailable" for each plan; whether that is a template default or real
stock is unverified. Check in the Console before ordering.

Add-ons (https://www.hetzner.com/cloud/regular-performance/): backups
"starting at €1.0980" (20% of the €5.49 plan; 7 daily slots, same server),
snapshots €0.0143/GB, floating IPv6 €1.00. Volume price: unverified (the
block storage page did not render a price).

Object Storage: €6.49/month including 1 TB storage and 1 TB egress, then
€0.0087 per TB-hour and €1 per TB egress; FSN1, NBG1, HEL1
(https://www.hetzner.com/storage/object-storage/). Object locking and
versioning are listed there.

Private networks: "The Networks feature is free. The traffic on the private
network interfaces is free"
(https://docs.hetzner.com/cloud/networks/faq/).

Firewall: free, stateful, attach to many servers
(https://docs.hetzner.com/cloud/firewalls/faq/,
https://www.hetzner.com/cloud/regular-performance/).

Load Balancer: LB11 €7.49, LB21 €21.49, LB31 €42.99
(https://www.hetzner.com/cloud/load-balancer/). "If you configure the
service ... with HTTPS, the encrypted connection will terminate at the Load
Balancer"; TCP services pass traffic through, with Proxy Protocol for the
client IP (https://docs.hetzner.com/cloud/load-balancers/faq/,
https://www.hetzner.com/cloud/load-balancer/ "you can just pass the
encrypted traffic through"). Which key exchange the HTTPS mode offers is not
documented: unverified. TCP passthrough keeps X25519MLKEM768 end to end.

Managed PostgreSQL: none; PostgreSQL 18 runs on a server we run, so the
roles, `ssl_groups` (PostgreSQL 18 parameter) and the CA are ours.

### 2.3 Reliability

Status page on 2026-12-16: an open "vSwitch coupling fault" since 2026-11-25
with the workaround to detach and reattach servers from the private network;
"Object Storage HEL: bucket creation temporarily unavailable" since
2026-11-18; routine LB and Object Storage maintenance
(https://status.hetzner.com/). The vSwitch fault concerns the coupling of
dedicated-server vSwitches with cloud networks; whether it affects a
cloud-only network is unverified.

## 3. one.com Cloud servers (VPS)

### 3.1 Company and jurisdiction

- one.com Group AB, registered in Sweden (559205-2400), Malmö; founded in
  Denmark in 2002; part of group.one
  (https://www.one.com/nl-nl/over-ons/).
- group.one is owned by funds of Cinven (a European private-equity firm,
  London) with Ontario Teachers' Pension Plan (Canada) as co-investor
  (https://www.cinven.com/news-insights/cinven-and-ontario-teachers-to-invest-in-the-combination-of-group-one-and-dogado-group/).
  Not from one.com's own pages; current ownership after 2023 unverified.
- Danish law and Danish courts (https://www.one.com/nl-nl/legal/algemene-voorwaarden/ 4.13).
- Privacy notice: "Onze servers bevinden zich in Denemarken"; it also says
  data may be processed "in de Verenigde Staten, India, Verenigde Arabische
  Emiraten en andere landen" by parties it shares data with
  (https://www.one.com/nl-nl/legal/privacy/ section 5). That section covers
  customer account data, not necessarily VPS contents.

### 3.2 Plans (owner's list, checked)

The VPS page confirms the specs: S 2 vCPU/4 GB/100 GB, M 4/8/200, L 8/16/400,
XL 12/24/600, XXL 16/32/800; setup €0, notice 15 days, contract 1 month,
5,000 IOPS, 1 Gbit/s, unlimited traffic, "Incl. IPv4-adres", "Incl.
IPv5-adres" (a typo on the page, probably IPv6), uptime guarantee 99.99%
(https://www.one.com/nl-nl/vps/). The page structured data holds
first-month prices (S €2.99, M €1.00, L €6.99, XL €9.99, XXL €14.99); the
later prices (S €4.99 ...) are from the owner's paste and did not render for
a script. IPv6 is supported by the firewall rules
(https://help.one.com/hc/en-us/articles/49757324836113-IP-Access-Rules-firewall-on-your-VPS).

- vCPU: "Je krijgt een vaste hoeveelheid vCPU, RAM en NVMe SSD-opslag
  toegewezen die niet gedeeld wordt met andere VPS-omgevingen", on OpenStack
  in one.com's own European data centres
  (https://www.one.com/nl-nl/vps/ FAQ). Whether a vCPU maps to a dedicated
  physical core is not stated; read it as reserved, unverified.
- Location: "Europese datacenters van one.com ... ISO 27001-gecertificeerd"
  (https://www.one.com/nl-nl/vps/ FAQ). No choice of location is shown; the
  API takes an `availabilityZone` (example "Zone01")
  (https://vps.one.com/docs/api). A second location: none found.
- Snapshots: one at a time, kept 24 hours. Backups add-on: daily full
  backup, each kept four days, price by tier (shown only in the dashboard)
  (https://help.one.com/hc/en-us/articles/33435509055761-Make-your-VPS-more-secure-with-Backups-add-on).
  The terms also impose automatic backups that count against disk space and
  "kan niet worden uitgeschakeld"
  (https://www.one.com/nl-nl/legal/algemene-voorwaarden/ 1.1, hosting
  terms; whether this applies to VPS is unclear).
- Firewall: "IP Access Rules", inbound only, IPv4 and IPv6, per protocol and
  port (help article above).
- Private network: exists ("If your server was connected to a private
  network, it stays connected",
  https://help.one.com/hc/en-us/articles/50512269002129-Redeploy-your-Cloud-Server-to-reinstall-from-scratch),
  but the API marks network endpoints as usable "only if it is included in
  your subscription (your support representative can provide more
  information)" (https://vps.one.com/docs/api). Price and availability on the
  standard plans: unverified.
- API: oneHome Public API v0.0.1 (OpenAPI 3.1) at
  https://vps.one.com/api/v1 (https://vps.one.com/docs/api). No Terraform
  provider found.
- Object storage, managed database, load balancer: none found on the VPS
  pages.
- DPA: the terms point to "Overeenkomst gegevensverwerker",
  https://www.one.com/static/info/data-processingagreement-nl.pdf
  (https://www.one.com/nl-nl/legal/algemene-voorwaarden/ 4.2); that URL now
  redirects to the help centre, so the DPA text could not be read:
  unverified.
- Uptime guarantee payout: the VPS page states 99.99% but neither it nor the
  general terms define a credit; the terms exclude liability for
  "onderbrekingen, storingen" for technical or maintenance reasons
  (https://www.one.com/nl-nl/legal/algemene-voorwaarden/). Treat the 99.99%
  as a target with no stated remedy.
- Status page lists one "VPS" component and no locations
  (https://status.one.com/).

### 3.3 Fit

one.com is a web-hosting company with a new VPS line. It is cheap for raw
compute, but it lacks what our design depends on: a second location for
backups, a documented private network on the standard plan (OpenBao must
sit on one), object storage, a published SLA remedy and a readable DPA. The
backups stay four days in an unstated place. Using it would mean a second
provider for the backups and a second sub-processor in the
verwerkersovereenkomst. Not recommended for OpenCash.

## 4. EU market scan

Three parallel scans read each provider's own pages. Their full sections, with
a URL for every claim, are appended as appendices A, B and C. The rows below
summarise them; the URLs are in the appendices.

| Provider | Owner, jurisdiction | Two EU locations, one account | Private net, firewall, S3, API/Terraform | Managed PostgreSQL 18 that fits | Starting setup per month | Support, track record |
|---|---|---|---|---|---|---|
| Hetzner | Hetzner Online GmbH, DE; owns its data centres | yes: NBG1/FSN1 (DE) and HEL1 (FI) | yes, all; free net and firewall; S3 €6.49/TB | none; self-run PG 18 | ~€49 (HEL1 prices; ~€25 if CX plans return) | ISO 27001 covers its DCs; open vSwitch fault since 2026-11-25 |
| UpCloud | UpCloud Oy, FI; co-location DCs; US subsidiary | yes: AMS, FRA, HEL, STO, CPH ... | yes, all free; S3 €5/250 GB; Terraform | yes: PG 15 to 18, `upadmin` not superuser, per-account CA; `verify-full` hostname and TLS groups unverified | €34 managed DB, €32 self-run | 24/7 in-house; 99.99/99.999% SLA with credits |
| OVHcloud | OVH Groupe SA, FR; Canadian court upheld an RCMP production order for EU-stored data (2025), charges 2026 | yes: GRA, SBG, RBX, PAR, FRA, WAW, MIL | yes; vRack free; S3 ~€1.77/250 GB | yes: PG 18, `avnadmin` not superuser, `verify-full` documented, backups in two regions; 2-day PITR on cheapest | ~€30 self-run, ~€73 managed | 24/7; Strasbourg fire 2021 |
| IONOS | IONOS Group SE, DE (United Internet 63.8%, Warburg Pincus 21.2%); US subsidiary | yes | yes; S3 in Berlin | PG 18 with a non-superuser, no-BYPASSRLS initial user; CA and `verify-full` unverified; price unverified | ~€25.50 self-run (Cubes) | BSI C5 |
| Cyso Cloud | Cyso, Alkmaar NL, Dutch-owned | yes: AMS and FRA | yes (OpenStack); S3 €0.055/GB with Object Lock; TCP LB €10.95 | closed beta, details unpublished | ~€68 self-run | office hours plus 24/7 emergency line; network incidents 2025 to 2026 |
| Exoscale | Akenes SA, CH; A1 Telekom Austria (América Móvil) | yes: FRA, MUC, VIE, MAD, SOF, ZAG | yes; free VPC; S3 ~€0.02/GB; Terraform | yes: PG 18 default, app role without BYPASSRLS, `verify-full` documented; public endpoint with IP filter, no private network; PITR from €99.86 | ~€100 self-run, ~€156 managed | paid support from €50; free support best effort |
| Scaleway | iliad group, FR | yes: PAR, AMS, WAW | yes | stops at PG 17 | ~€46 self-run | fr-par incidents 2024 to 2026 |
| TransIP | team.blue, BE (Hg, CPP) | Netherlands only (AMS, Alblasserdam) | yes; S3 €0.01/GB; community Terraform | none | ~€50 (€65 to €75 with offsite backup) | weekdays 08:00 to 24:00 |
| STACKIT | Schwarz Digits, DE | yes: EU01 (DE), EU02 (AT) | yes | PG 18 in beta; `verify-full` undocumented | ~€101 self-run, ~€148 managed | BSI C5 Type 2 |
| netcup | netcup GmbH, DE | DE and AT, no S3 | partial; no S3, no managed LB | none | ~€29 self-run, second provider for backups | budget |
| Leaseweb | OCOM group, NL; Leaseweb USA, Inc. in group | AMS, FRA as separate sales entities | yes, VPS private network unverified | none | ~€23 (VPS) to ~€99 (Public Cloud) | 24/7; ISO 27001, SOC 1/2; cyberattack Aug 2023 |
| Infomaniak | Geneva, founder- and foundation-owned | Switzerland only (adequacy decision) | yes (OpenStack) | none (MySQL only) | ~€30 to €36 | weekday phone |
| Elastx | Stockholm, SE | compute in Stockholm only | yes | PG 14 to 17 | ~€152 self-run | 24/7 included; two-day OpenStack disturbance June 2026 (third-party report) |
| T Cloud Public (Open Telekom Cloud) | T-Systems, DE; Deutsche Telekom holds 52.8% of T-Mobile US | yes: eu-de, eu-nl | yes | PG 13 to 18 in guide; `root` role rights and `verify-full` undocumented | ~€177 to €195 | 24/7; BSI C5, TISAX |
| one.com | one.com Group AB, SE; Cinven with Ontario Teachers' | no; servers in Denmark | firewall inbound only; private net only by arrangement; no S3; API v0.0.1, no Terraform | none | ~€15 for three S servers, plus backups and a second provider | 99.99% with no stated remedy |
| Contabo | Contabo GmbH, DE; owner KKR (US) | one EU S3 region | partial | none | ~€25.50 | Nuremberg outage Sept 2024 |
| Greenhost | The Sharing Group, NL | one location | no documented private net, no S3, no DPA found | none | ~€71 | data breach April 2026 (IBANs and e-mail of 59 customers) |
| Gcore | G-Core Labs S.A., LU; ownership not published; contract allows transfers outside the EEA | EU S3 only in Luxembourg-2 | yes | PG 13 to 15 beta | ~€48 plus volumes | outages 2024 and 2026 |

Two points hold across every managed database:

1. **The roles work everywhere that documents them.** UpCloud `upadmin`,
   OVHcloud `avnadmin`, Exoscale and IONOS all give a non-superuser admin
   that can `CREATE ROLE`, so `opencash LOGIN NOSUPERUSER NOBYPASSRLS` is
   possible. The scans disagree on whether Aiven-style `avnadmin` holds
   `BYPASSRLS` itself (Exoscale: yes; OVHcloud: not listed); it does not
   matter for our app role, but whoever holds that admin password can act as
   the app.
2. **The database TLS key exchange is classical unless the operator changes
   it.** PostgreSQL 18's `ssl_groups` defaults to `X25519:prime256v1`
   (https://www.postgresql.org/docs/18/runtime-config-connection.html). No
   managed provider documents a change. Our client offers X25519MLKEM768
   (`docs/ARCHITECTURE.md` 4.1), so on a managed database the app-to-database
   hop would negotiate classical X25519 over the private network. On a
   self-run PostgreSQL 18 built against OpenSSL 3.5 or newer we set
   `ssl_groups` ourselves. `post-quantum-required.md` says "never claim
   post-quantum safety for a path no test shows"; a managed database makes
   that path classical. This is a trade-off for the owner.

No provider documents X25519MLKEM768 on a TLS-terminating load balancer. All
that sell one offer TCP passthrough, which keeps our rustls handshake. With
one app server, no load balancer is needed at the start.

## 5. Ranking for OpenCash

1. **Hetzner (stay).** Own data centres in Germany and Finland under one
   ISO 27001 scope, already in the verwerkersovereenkomst, free private
   network and firewall, 20 TB traffic, S3 in both countries. Self-run
   PostgreSQL 18 gives the roles, the CA and post-quantum TLS to the
   database under our control. Cost: more operations work (patching,
   backups, restore tests) and a recent price rise.
2. **UpCloud (best managed option).** Finnish, 24/7 support, free SDN and
   firewall, managed PostgreSQL 18 from €9 with automatic off-site backups in
   another city, a documented non-superuser admin and a per-account CA. It
   saves the database work. Open: `verify-full` hostname, classical TLS to
   the database, Starter plans on previous-generation CPUs, co-location data
   centres outside its ISO scope.
3. **OVHcloud.** Cheapest credible managed PostgreSQL 18 with documented
   `verify-full` and two-region backups. The Canadian production order shows
   that a non-EU subsidiary can expose EU data; the 2021 fire is a reminder to
   keep backups elsewhere.
4. **IONOS.** Cheap and German with PostgreSQL 18 and C5, but `verify-full`
   and the database price are not documented; partly owned by Warburg Pincus.
5. **Cyso Cloud.** Dutch-owned with Amsterdam and Frankfurt in one account,
   but its database is a closed beta and support is office hours; ~€68.
6. **Exoscale.** The best-documented managed PostgreSQL, but no private
   network to the database, a Swiss contract and ~€100 to €156.
7. **Scaleway.** Fine with self-run PostgreSQL (~€46), managed stops at 17.

Not recommended for OpenCash: TransIP (Netherlands only), STACKIT and T Cloud
(too costly for a pilot), netcup and Infomaniak (no second EU location for
backups on one provider), Elastx (Stockholm only, no PG 18), Leaseweb (split
entities, US sister), one.com (no second location, private network only by
arrangement, no SLA remedy, DPA unreadable), Contabo (US owner, Nuremberg
outage), Greenhost (2026 breach, no DPA found), Gcore (opaque ownership,
transfers outside the EEA).

## 6. Recommendation

Stay on Hetzner with self-run PostgreSQL 18. Do not mix providers: Hetzner
already covers two countries for the backups, and a second provider adds a
sub-processor, a second DPA and 14 days' notice to every vereniging.

Choose UpCloud instead only if the owner prefers a managed database over
the team running PostgreSQL. That trade gives up post-quantum TLS on the
database hop (classical X25519 inside the private network) and needs a trial
that proves `verify-full` against `*.db.upclouddatabases.com` and runs
`database/roles.sql` as `upadmin`. A move also changes the memories
`hosting-hetzner-eu.md` and `backups-two-hetzner-locations.md`,
`docs/ARCHITECTURE.md` (hosting, 4.1, 4.13 sub-processors) and the
verwerkersovereenkomst; that is an owner decision.

## 7. Starting configurations (pilot, 2 to 3 verenigingen)

Prices excluding VAT; Dutch VAT (21%) applies on top unless the stichting
can recover it.

### Hetzner (recommended)

| Part | Choice | €/month | Source |
|---|---|---|---|
| App | CPX22, 2 vCPU, 4 GB, 80 GB, HEL1 | 16.99 | https://www.hetzner.com/cloud/regular-performance/ |
| Database | CPX22, PostgreSQL 18 self-run, HEL1 | 16.99 | same |
| Server backups | 20% of the DB server (7 daily, same site) | 3.40 | same (add-on box) |
| OpenBao | CPX02, 1 vCPU, 1 GB, HEL1 | 5.49 | same |
| Off-site backups | Object Storage in NBG1 (1 TB incl.), encrypted `pg_dump`/WAL and the OpenBao snapshot | 6.49 | https://www.hetzner.com/storage/object-storage/ |
| Network, firewall | private network, Cloud Firewall | 0 | https://docs.hetzner.com/cloud/networks/faq/, https://docs.hetzner.com/cloud/firewalls/faq/ |
| **Total** | | **~€49.36** | |

If the Cost-Optimized CX23 (2 vCPU, 4 GB, €5.99) becomes orderable again,
app and database drop to €5.99 each and the total to about €25. Putting the
servers in Nuremberg instead costs about €8 more (CPX22 €19.99, CPX02 €6.49).

### UpCloud (runner-up, managed database)

| Part | Choice | €/month | Source |
|---|---|---|---|
| App | Starter 2 vCPU, 4 GB, 30 GB, NL-AMS1 | 12 | https://upcloud.com/pricing/ |
| Database | Managed PostgreSQL 18 Developer 2 GB, 1 vCPU, 3-day PITR, NL-AMS1 (its backups go to DE-FRA1) | 14 | https://upcloud.com/pricing/, https://upcloud.com/docs/products/managed-postgresql/backups/ |
| OpenBao | Starter 1 vCPU, 1 GB | 3 | https://upcloud.com/pricing/ |
| Our own backups | Object Storage EUROPE-1 (FI-HEL2), 250 GB | 5 | https://upcloud.com/pricing/, https://upcloud.com/docs/products/managed-object-storage/availability/ |
| Network, firewall, IPv6 | SDN, firewall, IPv6 | 0 | https://upcloud.com/pricing/ |
| **Total** | | **€34** | |

With a Premium app server (2 vCPU, 4 GB, MaxIOPS, 99.999% SLA, €26) the
total is €48. A self-run database on a second Starter 2/4 server (€12) with
Simple Backups week plan (+20%, €2.40) gives €34.40.

## 8. Growing to a few hundred verenigingen

The load is small: bookkeeping traffic from a few thousand users. Growth
shows first in database size, documents in object storage and backups.

- **Hetzner:** app CPX32 (4 vCPU, 8 GB, €30.49); database on dedicated vCPU
  CCX13 (2 vCPU, 8 GB, €36.99) plus a streaming replica in NBG1 (CPX32,
  €35.99) for failover; OpenBao unchanged; Object Storage €6.49 plus about
  €6.35 per extra TB-month (€0.0087 × 730 h). About €120 to €130 per month.
- **UpCloud:** app Premium 8 GB/2 vCPU (€38); database Standard 8 GB/2 vCPU
  with 15-day PITR (€60) plus a second node for HA (-10%, €54); Object
  Storage in 250 GB steps of €5. About €160 to €170 per month.
- A load balancer is only needed for a second app server; use TCP
  passthrough (Hetzner LB11 €7.49, UpCloud Essentials €0).

## 9. What could not be verified

- UpCloud: whether PG 18 is GA or preview (API example shows preview);
  whether the server certificate allows `verify-full`; which TLS groups the
  managed PostgreSQL and the load balancer offer; whether `upadmin` holds
  BYPASSRLS; the current shareholder breakdown; outage history beyond two
  weeks; shared or dedicated vCPU on Starter and Premium.
- Hetzner: stock of each plan (pages carry "currently unavailable"); volume
  price; LB TLS groups in HTTPS mode; the scope of the open vSwitch fault.
- one.com: the DPA text (URL redirects), the backup add-on price, the
  private network price, any SLA remedy, the data centre location beyond
  "Denmark" in the privacy notice, and the post-first-month prices (taken
  from the owner's paste).
- CLOUD Act exposure through EU-parented companies with US subsidiaries
  (UpCloud, Hetzner, OVHcloud, IONOS, Leaseweb) is a legal question; no
  lawyer has looked at it.
- The market-scan unknowns are listed per provider in the appendices.


---

## Appendix A: Netherlands and Gcore

# EU hosting providers for OpenCash: TransIP, Leaseweb, Greenhost, Cyso, Gcore

Researched 2026-12-16 from each provider's own pages (curl with User-Agent `opencash-check`, WebFetch, and a headless browser for JavaScript-rendered pages). No account was created. Prices are EUR per month excluding VAT unless stated. "Not verified" means the provider's own pages did not say it and nothing was guessed.

What OpenCash needs, for reference: one app server (Rust/Axum, terminates TLS itself with rustls and X25519MLKEM768), PostgreSQL 18 over TLS with `sslmode=verify-full`, own roles without BYPASSRLS, one small OpenBao server on a private network, encrypted backups in two separate EU locations, pilot of 2 to 3 associations growing to a few hundred.

### Cross-cutting findings

- **Managed PostgreSQL 18:** none of the five offers it. TransIP, Leaseweb and Greenhost have no managed PostgreSQL at all. Cyso's Cloud Databases is still a closed beta with no published version, price or role model. Gcore's Managed PostgreSQL is a beta that supports PostgreSQL 13, 14 and 15 only. With any of these five, OpenCash runs PostgreSQL 18 itself on a VM, which also settles the superuser/BYPASSRLS and `verify-full` questions (we own the cluster, the CA and the roles).
- **Load balancer and X25519MLKEM768:** no provider documents the TLS key-exchange groups of its TLS-terminating load balancer. All four that sell a load balancer offer a plain TCP mode, so TLS can pass through to rustls. Until there is more than one app server, a load balancer is not needed.
- **Two EU locations for backups:** possible at Leaseweb (Amsterdam and Frankfurt, but Frankfurt is a separate sales entity), Cyso (Amsterdam and Frankfurt regions, same account), Gcore (many EU regions, but S3 Standard object storage in the EU only in Luxembourg-2) and TransIP only inside the Netherlands (Amsterdam and Alblasserdam). Greenhost has one location and no object storage.

### 1. TransIP

### Ownership and CLOUD Act
- TransIP B.V., Vondellaan 47, 2332 AA Leiden, KvK 24345899: <https://www.transip.nl/legal-and-security/registratiegegevens/>
- TransIP is part of team.blue: <https://www.transip.nl/over-transip/>. team.blue's address is Skaldenstraat 121, 9042 Gent, Belgium: <https://team.blue/about-us/>.
- team.blue's investors (not on team.blue's own about page): Hg remains the largest investor, CPP Investments (Canada Pension Plan) took about 20% in July 2024, founders remain cornerstone investors: <https://hgcapital.com/insights/team-blue-welcomes-new-investment-from-cpp/>, <https://www.newswire.ca/news-releases/team-blue-welcomes-new-investment-from-cpp-investments-in-transaction-worth-eur4-8bn-826840633.html>. Hg is a UK private-equity firm; no US parent found.
- TransIP's own CLOUD Act page says it runs on "een compleet EU-gebaseerd ecosysteem" and explains the CLOUD Act risk of US providers, without stating outright that TransIP is out of reach: <https://www.transip.nl/eu-versus-vs/>.
- Not verified: whether any team.blue group company is US-incorporated.

### Locations
- VPS in Amsterdam (AMS0) or Alblasserdam (RTM0), both in the Netherlands: <https://www.transip.nl/vps/infrastructuur/>, <https://www.transip.nl/vps/>.
- Two separate EU locations: yes, but both Dutch (Amsterdam and Alblasserdam, about 60 km apart). No location outside the Netherlands.

### Network, backups, storage, API
- Private network: €2.50, unlimited VPSs, unlimited traffic between them: <https://www.transip.nl/vps/private-network/>. Not verified: whether one private network spans AMS0 and RTM0.
- Firewall: free VPS firewall, per-port and per-source rules: <https://www.transip.nl/vps/firewall/>. Not stated whether it is stateful or applies to the private network.
- Snapshots: 1 included per VPS: <https://www.transip.nl/vps/>.
- Backups: free backup every 4 hours (9 slots), weekly backups in the Back-up add-on (€5), offsite backups €10 per VPS stored in a different availability zone: <https://www.transip.nl/vps/back-ups/>, <https://www.transip.nl/vps/>.
- Object Store: €0.01 per GB per month, egress €0.01 per GB, ingress and requests free, S3 and Swift API, stored in the Netherlands, replicated three times across three availability zones: <https://www.transip.nl/object-store/>, <https://www.transip.nl/openstack/prijzen/>.
- API: TransIP REST API: <https://www.transip.nl/nieuws/de-nieuwe-transip-rest-api-is-live/>. Terraform: only a community provider `aequitas/transip` (v0.1.27, June 2025), not by TransIP: <https://registry.terraform.io/providers/aequitas/transip/latest>.

### Managed PostgreSQL
- None. The sitemap (<https://www.transip.nl/sitemap.xml>) lists no database product; `/databases/` and `/managed-database/` return 404. The OpenStack price list mentions no managed databases: <https://www.transip.nl/openstack/prijzen/>.

### DPA, certifications
- The verwerkersovereenkomst is part of the agreement documents (general terms list it): <https://transip.eu/knowledgebase/legal-security/946-data-processor-agreements-at-transip>, <https://www.transip.nl/legal-and-security/algemene-voorwaarden/>.
- ISO 27001:2022 (the page says it checks "ons gehele security-beleid", which reads as company-wide), NEN 7510:2024, ISO 9001:2015: <https://www.transip.nl/legal-and-security/certificeringen/>. The scope statements sit in certificate PDFs I did not read.

### Prices
VPS (from <https://www.transip.nl/vps/>), "vanaf" prices, unlimited traffic, 100 GB NVMe, vCPU "shared of dedicated" (the "vanaf" price is presumably shared; dedicated price not shown):

| Role | Plan | Spec | Price |
|---|---|---|---|
| App | V3 | 2 vCPU, 4 GB | €20 |
| DB | V3 | 2 vCPU, 4 GB | €20 |
| OpenBao | V1 or V2 | 1 vCPU, 1 or 2 GB | €5 or €10 |
| Private network | | | €2.50 |
| Object Store 250 GB | NL | | €2.50 + egress |
| Optional | Back-up add-on €5, offsite backup €10 per VPS | | |

About €50 per month without the backup add-ons, €65 to €75 with offsite backup on the database server. IPv4/IPv6 count per VPS is not stated on the VPS page.
OpenStack instances (alternative): 2 vCPU/4 GB €38.04: <https://www.transip.nl/openstack/prijzen/>.

### Load balancer
- HA-IP €3.50 and HA-IP Pro (load balancer) €11.99: <https://www.transip.nl/vps/ha-ip/>, <https://www.transip.nl/vps/ha-ip/pro/>. Modes HTTP, HTTPS, HTTP/2, TCP and Proxy; SSL termination with Let's Encrypt.
- TCP mode lets the VPS hold the certificates (passthrough); Proxy mode adds the PROXY protocol: <https://www.transip.eu/knowledgebase/522-what-are-different-modes-ha-ip>.
- Not documented: TLS versions or key-exchange groups of HA-IP's own termination. Use TCP or Proxy mode.
- OpenStack load balancers from €13.13: <https://www.transip.nl/openstack/prijzen/>.

### Support and track record
- Support Monday to Friday 08:00 to 00:00, weekends and holidays 09:00 to 19:00, through the control panel message system, reply within 60 minutes; not 24/7: <https://www.transip.nl/transip/contact/>.
- SLA 99.99% for VPS with compensation: <https://www.transip.nl/legal-and-security/beschikbaarheid/>.
- Status page TransNOC: <https://www.transnoc.nl/> (shows current status only, no history found).
- Incidents: STACK data loss for tens to hundreds of (mainly free) users after disk failures, September/October 2020: <https://www.emerce.nl/nieuws/dataverlies-hoster-transip>. AMS-IX outage in 2022 reduced reachability (secondary report): <https://dutchitchannel.nl/695106/storing-bij-amx-is-leidde-tot-problemen.html>. No major 2024 to 2026 outage found; without a status history this is not verified.

### 2. Leaseweb

### Ownership and CLOUD Act
- Leaseweb says its headquarters are in Amsterdam and that customer data "is not subject to US laws such as the CLOUD Act": <https://www.leaseweb.com/en/about-us/sovereignty>.
- The same page lists the sales entities, including **Leaseweb USA, Inc.**: Leaseweb Netherlands B.V., Leaseweb USA, Inc., Leaseweb Singapore, Leaseweb Deutschland GmbH, Leaseweb UK, Japan, Hong Kong, Canada, Australia. Leaseweb USA, Inc. is DPF-certified: <https://www.leaseweb.com/en/about-us/security-certifications>, <https://www.leaseweb.com/en/about-us/legal/personal-data-protection-acts>.
- Parent: Leaseweb belongs to OCOM (Amsterdam), led by founder Con Zwinkels (secondary sources; Leaseweb's own pages I read do not name the parent): <https://en.wikipedia.org/wiki/Leaseweb>, <https://www.dutchitchannel.nl/news/599119/svenja-de-vos-en-lex-boost-benoemd-tot-co-ceos-van-leaseweb-global>.
- Assessment: EU parent, but the group has a US sister company. Whether a US affiliate gives US authorities "possession, custody or control" over data held by Leaseweb Netherlands B.V. is a legal question I cannot settle; it is more exposure than a group with no US entity.

### Locations
- EU data centres: AMS-01 (Haarlem), AMS-02 (Schiphol-Rijk), FRA-01 and FRA-14 (Frankfurt), plus London and others outside the EU: <https://www.leaseweb.com/en/why-leaseweb/platform/data-centers>.
- Public Cloud (OpenStack) in the Netherlands is a separate, newer offering; Germany, UK, US and others use the older platform: <https://www.leaseweb.com/en/products-services/cloud/public-cloud-openstack/pricing>, <https://www.leaseweb.com/en/products-services/cloud/public-cloud/pricing>.
- Two EU locations: yes (Amsterdam and Frankfurt). Each country is a separate Leaseweb sales entity with its own contract and KYC ("If this is your first order with this Leaseweb Sales Entity"): <https://www.leaseweb.com/en/products-services/cloud/virtual-private-server>.

### Network, backups, storage, API
- VPS: 1 IPv4 + 1 IPv6, free network firewall, 1 snapshot free, Acronis backup as add-on, API: <https://www.leaseweb.com/en/products-services/cloud/virtual-private-server>, <https://kb.leaseweb.com/?p=12417>. The VPS knowledge-base page does not mention private networking for VPS; not verified that VPSs can share a private network.
- Public Cloud: free private networking, security groups, one snapshot slot per instance, Acronis backup add-on, one IPv4 only, no floating IPs: <https://www.leaseweb.com/en/products-services/cloud/public-cloud>. NL OpenStack: OpenStack APIs and Terraform: <https://www.leaseweb.com/en/products-services/cloud/public-cloud-openstack>.
- Object Storage, S3-compatible, Netherlands, Germany, UK, US, Canada, Singapore. NL on-demand €0.01733 per GB (0 to 50 TB), egress €0.0022 per GB, PUT €0.00382 per 1,000: <https://www.leaseweb.com/en/products-services/object-storage>.
- Terraform: `LeaseWeb/leaseweb` provider, v1.32.1, October 2026, published under the LeaseWeb namespace (registry tier "community"): <https://registry.terraform.io/providers/LeaseWeb/leaseweb/latest>.

### Managed PostgreSQL
- None found. The product menu has no database service (<https://www.leaseweb.com/en/products-services/cloud>); the only database item is an unmanaged install on dedicated servers: <https://blog.leaseweb.com/2022/09/13/unmanaged-database-installation/>.

### DPA, certifications
- DPA is clause 8 of each sales entity's local Sales Terms; a separate DPA on request: <https://www.leaseweb.com/en/about-us/legal/personal-data-protection-acts>.
- ISO 27001:2022 per company (Leaseweb Netherlands B.V., Deutschland, UK, USA, Singapore, Canada), certified by EY CertifyPoint covering organisational, personnel, physical, systems and network security and continuity; SOC 1 Type 2, SOC 2 Type II (NL), PCI DSS limited to physical security at named data centres, HIPAA and NEN 7510 third-party statements, CISPE code: <https://www.leaseweb.com/en/about-us/security-certifications>.

### Prices
VPS (shared hypervisor resources, AMD EPYC, NVMe, 30 TB traffic): VPS 1 = 4 vCPU, 6 GB, 100 GB for €6.27; VPS 2 = 6 vCPU, 16 GB for €8.54: <https://www.leaseweb.com/en/products-services/cloud/virtual-private-server>. VPS locations are shown only as a map image; not verified which cities.

Public Cloud NL (OpenStack), monthly = 1-month savings plan: dedicated M7A.MEDIUM 1 vCPU/4 GB €24.52, C7A.MEDIUM 1/2 €19.62, C7A.LARGE 2/4 €39.24; shared C6A.LARGE 2/4 €30.35, M6A.LARGE 2/8 €34.68; block storage €0.07 per GB; public IPv4 €2.70; 1 TB egress included, then €2.20 per TB: <https://www.leaseweb.com/en/products-services/cloud/public-cloud-openstack/pricing>.

| Setup | App | DB | OpenBao | Extras | Total |
|---|---|---|---|---|---|
| VPS | VPS 1 €6.27 | VPS 1 €6.27 | VPS 1 €6.27 | object storage 250 GB about €4.33 | about €23 (no confirmed private network) |
| Public Cloud NL, shared | C6A.LARGE €30.35 | C6A.LARGE €30.35 | C7A.MEDIUM €19.62 | 3×40 GB block €8.40, 2 IPv4 €5.40, object storage €4.33 | about €99 |

### Load balancer
- NL Public Cloud: lsw.lb.small €11.02: <https://www.leaseweb.com/en/products-services/cloud/public-cloud-openstack/pricing>.
- The (older) Public Cloud load balancer is HAProxy-based with HTTPS termination or TCP mode, and the knowledge base recommends TCP to forward TLS: <https://kb.leaseweb.com/products/public-cloud/managing-the-load-balancer-of-public-cloud>. TLS groups of termination: not documented.

### Support and track record
- Basic SLA free with VPS and dedicated servers: 24/7 phone support, 12-hour response; paid tiers down to 30 minutes: <https://www.leaseweb.com/en/products-services/service-level-agreements>. Public Cloud claims "24/7 human support" and a 99.99% SLA: <https://www.leaseweb.com/en/products-services/cloud/public-cloud-openstack>.
- Status page: <https://www.leasewebstatus.com/> (incidents, maintenance, RSS).
- Incident: cyberattack in August 2023; critical systems taken offline, downtime for a small number of cloud customers, parts of the portal unavailable: <https://www.techzine.eu/news/security/110586/cyber-attack-hits-international-hosting-service-of-leaseweb/>.

### 3. Greenhost

### Ownership and CLOUD Act
- Greenhost BV, Science Park 400, 1098 XH Amsterdam, KvK 62576593: <https://greenhost.net/contact/>.
- Since December 2024 part of The Sharing Group (TSG), which is moving to steward ownership: <https://greenhost.net/blog/2024/12/11/greenhost-joins-forces-with-the-sharing-group-tsg/>. TSG describes itself as Amsterdam-based and steward-owned through The Sharing Foundation (secondary source): <https://help.mywheels.nl/en/articles/255369-what-is-the-sharing-group>.
- No US parent or subsidiary found.

### Locations
- VPS "located in the Netherlands"; one location: <https://greenhost.net/products/vps/>. The infrastructure page names transit (FiberRing, IX-reach, AMS-IX) and Ceph storage but no data centre or second site: <https://greenhost.net/infrastructure/>.
- Two separate EU locations: no.

### Network, backups, storage, API
- Backups: daily disk-image backups, 7 daily and 4 weekly, about one third of the disk cost, restores billed hourly, storage location not named: <https://greenhost.net/helpdesk/vps/backups/>.
- Private network, IPv6, firewall product, API, Terraform: not documented on the product or helpdesk pages: <https://greenhost.net/products/vps/>, <https://greenhost.net/helpdesk/vps/configuration/>. Cloud-init is supported (2021): <https://greenhost.net/blog/2021/03/02/greenhost-vpss-now-support-cloud-init/>.
- Object storage: none listed: <https://greenhost.net/products/>.

### Managed PostgreSQL
- None. Managed services cover Zimbra, GlobaLeaks, VPN, Jitsi, Etherpad, Docker: <https://greenhost.net/products/managed/>.

### DPA, certifications
- The terms and conditions do not contain processor terms: <https://greenhost.net/legal/terms-and-conditions/>. A 2018 newsletter says Greenhost was developing a general verwerkersovereenkomst; how to obtain it is not documented: <https://greenhost.nl/blog/2018/05/08/nieuwsbrief-avg/>.
- ISO 27001: none found on the legal or infrastructure pages.

### Prices
<https://greenhost.net/products/vps/>, excluding VAT, pay per second, SSD with triple replication:

| Role | Plan | Spec | Price |
|---|---|---|---|
| App | Green 4 | 2 vCPU, 4 GiB, 40 GiB, 4 TiB traffic | €31.54 |
| DB | Green 4 | same | €31.54 |
| OpenBao | Green 1 | 1 vCPU, 1 GiB, 10 GiB, 1 TiB | €7.89 |

About €71 plus backups; no second location possible. Shared or dedicated vCPU and IPv4/IPv6: not stated.

### Load balancer
- None offered.

### Support and track record
- Support Monday to Friday 09:00 to 17:00 CET, e-mail and form; status page <https://status.greenhost.net>: <https://greenhost.net/contact/>.
- Outage 26 August 2021, about 4.5 hours, network fault; 67 VPSs down until restarted: <https://greenhost.net/blog/2021/09/01/reason-for-outage-26-august-2021/>.
- Customer data breach April 2026: a staff-only API endpoint with wrong access control exposed names, billing e-mail, IBANs and domain lists of 59 customers; reported to the AP: <https://greenhost.net/blog/2026/05/22/customer-data-breach/>.

### 4. Cyso (Cyso Cloud, formerly Fuga Cloud)

### Ownership and CLOUD Act
- Cyso B.V., Wognumsebuurt 3, 1817 BH Alkmaar, KvK 37133395; directors Paul Bankert, Sven Visser, Tjebbe de Winter: <https://cyso.com/impressum>.
- "The oldest independent cloud and managed hosting provider in the Netherlands", founded 1997; Fuga Cloud (2016) fully integrated in 2025: <https://cyso.com/about-cyso>. "100% EU-owned and operated": <https://cyso.com/services/cloud-load-balancers>.
- No US parent or subsidiary found. Cyso's docs do not mention the CLOUD Act: <https://cyso.com/docs/faq/security-privacy>.

### Locations
- Regions Amsterdam (AMS) and Frankfurt (FRA), Tier 3 data centres, three availability zones; more regions under investigation: <https://cyso.com/services/cloud-compute>, <https://cyso.com/cyso-clouds-european-expansion-exploration>.
- Two separate EU locations: yes, in one account. Object storage region is selectable (Amsterdam or Frankfurt): <https://cyso.com/services/object-storage>.

### Network, backups, storage, API
- Private networks (VPC), security groups, DDoS protection: <https://cyso.com/platform>, <https://cyso.com/services/cloud-compute>.
- Pricing page: snapshot storage, image storage and volume backup €0.080 per GB; volumes Tier-1 €0.095 per GB; floating IPv4 €1.99; IPv6 /48 free: <https://cyso.com/pricing>.
- Object storage €0.055 per GB, egress €0.055 per GB, ingress free, S3-compatible, Object Lock and versioning, Amsterdam or Frankfurt; no encryption at rest by default (SSE-C supported): <https://cyso.com/services/object-storage>, <https://cyso.com/docs/faq/security-privacy>.
- API: vanilla OpenStack API, Terraform through the OpenStack provider, cloud-init: <https://cyso.com/services/cloud-compute>.
- Instance bandwidth: "Bandwidth is the only usage-based variable on top"; the price per GB for instance traffic is not on the pricing page. Not verified.

### Managed PostgreSQL
- Cloud Databases is a **beta** with an application form; PostgreSQL on Kubernetes, PITR, forking, IP allow-listing, REST API: <https://cyso.com/services/cloud-databases>. The FAQ says "full administrative access to create, modify, and manage database users", but does not say whether the admin user is a superuser, whether roles without BYPASSRLS can be created, which PostgreSQL versions exist, or how to obtain the CA certificate. No price. The SLA excludes beta features: <https://cyso.com/service-level-agreement>.

### DPA, certifications
- DPA on request via support@cyso.cloud; data stored only in Cyso's own racks: <https://cyso.com/docs/faq/security-privacy>.
- ISO/IEC 27001, NEN 7510, SOC 2 Type II report, KCSP: <https://cyso.com/trust-centre>. The impressum still lists ISO/IEC 27001:2013 and NEN 7510:2011: <https://cyso.com/impressum>. Scope: not stated on these pages.

### Prices
<https://cyso.com/pricing>, excluding VAT, hourly, capped at the monthly price:

| Role | Flavor | Spec | Price |
|---|---|---|---|
| App | s5.small | 2 vCPU, 8 GB, 50 GB | €17.50 |
| DB | s5.small | 2 vCPU, 8 GB, 50 GB | €17.50 |
| OpenBao | s5.small (smallest flavor; c5.small 2 vCPU/4 GB is €22) | | €17.50 |
| IPv4 | 1 floating IP for the app | | €1.99 |
| Object storage 250 GB, Frankfurt | | | €13.75 + egress |

About €68 per month plus volume backups and instance bandwidth. Shared or dedicated vCPU: not stated (instances "share pooled hardware": <https://cyso.com/services/cloud-compute>).

### Load balancer
- OpenStack Octavia; HTTP, HTTPS, TCP and UDP listeners; Small €10.95: <https://cyso.com/services/cloud-load-balancers>, <https://cyso.com/pricing>. TCP listener gives passthrough to rustls. TLS settings for terminated HTTPS: not documented.

### Support and track record
- Cyso Cloud support desk Monday to Friday 09:00 to 17:00 by phone, e-mail support@cyso.cloud: <https://cyso.com/contact>. A 24/7 emergency number is listed for Cyso: <https://cyso.com/impressum>. SLA 99.99%, credits 10 to 50%: <https://cyso.com/service-level-agreement>.
- Status pages: <https://status.cyso.com/> and <https://status.fuga.cloud/> (history RSS). Recent Cyso Cloud entries include "[FRA] Networking issues" (27 Nov 2026), "[EMK] Managed Kubernetes Unavailability" (22 Oct 2026), "Degraded connectivity between regions AMS and FRA" (5 Sep 2026) and "[AMS] Degraded Volume Service" (1 Sep 2026): <https://status.fuga.cloud/history.rss>.
- January 2022: a supplier technician cut both power feeds of a rack at Equinix; SAN storage unavailable, VMware servers crashed for several hours (managed-hosting platform): <https://status.cyso.com/incidents/2x4q3dlgvgm7>.
- December 2025: Amsterdam virtual networking outage for public-network instances: <https://status.fuga.cloud/incidents/b9mwwsyk3h28>.

### 5. Gcore

### Ownership and CLOUD Act
- G-Core Labs S.A., 2 rue Edmond Reuter, L-5326 Contern, Luxembourg, is the contracting party: <https://gcore.com/legal>. Headquarters Luxembourg, offices in Vilnius, Krakow, Belgrade, Nicosia, Tbilisi, Tashkent, Seoul: <https://gcore.com/about>.
- Ownership: not published by Gcore. Aggregators name Wargaming and others as investors and disagree: <https://www.cbinsights.com/company/gcore>. Not verified.
- US exposure: US data centres (Chicago, Manassas, Santa Clara) and a US phone line: <https://gcore.com/pricing/cloud>, <https://gcore.com/about>. I found no statement whether a US subsidiary exists. The MSA lets Gcore and its affiliates transfer customer content to countries outside the EEA (clause 8.4), and Gcore uses Zendesk Inc. (USA) for support: <https://gcore.com/legal>.

### Locations
- EU cloud regions in the price list: Amsterdam, Darmstadt, Frankfurt-2, Helsinki, Luxembourg (-2, -3), Paris-2, Sines-2/-3 (Portugal), Warsaw; also Lefdal (Norway, EEA) and London: <https://gcore.com/pricing/cloud>.
- Two separate EU locations: yes for compute. S3 Standard object storage in the EU only in Luxembourg-2; S3 Fast in Sines-2 (and London-2): <https://docs.gcore.com/storage/manage-object-storage/s3-service-urls-and-default-region-names.md>.

### Network, backups, storage, API
- Private networks, subnets, routers, security groups, floating and reserved IPs: <https://docs.gcore.com/cloud/llms.txt>.
- Volume snapshots and scheduled snapshots: <https://docs.gcore.com/cloud/virtual-instances/snapshots/set-up-automatic-snapshot-creation.md>.
- Traffic for VMs: unlimited, ingress and egress free: <https://docs.gcore.com/cloud/bandwidth-and-traffic.md>.
- Object storage: S3 Standard €0.014 per GiB, 10 GiB free, external traffic €0.009 per GB; prices "vary by location": <https://gcore.com/pricing/cloud>.
- API, SDKs and Terraform listed under Developer Tools: <https://docs.gcore.com/llms.txt>. Not verified: the Terraform registry name (`gcore/gcore` returned "not found").

### Managed PostgreSQL
- Beta, free during beta, 100 GB limit: <https://docs.gcore.com/cloud/managed-database-postgresql.md>.
- Supports PostgreSQL 13, 14 and 15 only; no PostgreSQL 18. Users are created with role attributes such as `INHERIT`, `LOGIN`, `CREATEDB`; superuser, BYPASSRLS and CA download are not documented; automatic backups mentioned, PITR not documented: <https://docs.gcore.com/cloud/managed-database-postgresql/manage-postgresql-servers.md>.

### DPA, certifications
- The DPA is an integral part of the MSA (clause 9.7, 9.8); the DPA text is linked from the legal page: <https://gcore.com/legal>.
- ISO 27001 and PCI DSS claimed without version or scope on the page; Trust Center at <https://trustcentre.gcore.com/>: <https://gcore.com/secure-infrastructure>.

### Prices
<https://gcore.com/pricing/cloud>, the default listing (region not shown; "Prices do not include VAT and vary by location"), dedicated vCPUs, free egress:

| Role | Flavor | Spec | Price |
|---|---|---|---|
| App | g2-standard-2-4 | 2 vCPU, 4 GB | €17.86 |
| DB | g2-standard-2-4 | 2 vCPU, 4 GB | €17.86 |
| OpenBao | g2-standard-1-2 | 1 vCPU, 2 GB | €8.93 |
| Object storage 250 GiB Luxembourg-2 | | | about €3.36 |

About €48 per month plus volumes and public IPs, whose prices I did not verify. Older g0 flavors are cheaper (g0-standard-2-4 €12.32).

### Load balancer
- Listener protocols TCP, UDP, HTTP, HTTPS, Terminated HTTPS, Prometheus; pool protocols include PROXY and PROXY V2 on TCP listeners: <https://docs.gcore.com/cloud/networking/create-and-configure-a-load-balancer.md>. Standard lb1-1-2 €15.18: <https://gcore.com/pricing/cloud>. TLS groups of termination: not documented.

### Support and track record
- 24/7 technical support by portal, phone (Luxembourg, Germany, USA), WhatsApp, e-mail: <https://gcore.com/about>.
- Status page: <https://status.gcore.com/>.
- Luxembourg data centre power outage 28 March 2024 (generator overheated): <https://status.gcore.com/incidents/3jrh6jm9f15z>. Frankfurt-2 network incident 9 February 2026, VM availability hit for about 16 hours: <https://status.gcore.com/cmlf3s9t600s5c4qe1jgof4il>. Amsterdam storage cluster blocked writes, 4 March 2026: <https://status.gcore.com/cmmc9sblw01xfsxo3o62123j4>.

### What I could not verify

- TransIP: whether a private network spans Amsterdam and Alblasserdam; price of dedicated vCPU; status history.
- Leaseweb: VPS data centre cities; private networking for VPS; the OpenStack NL load balancer's TCP passthrough (documented for the older platform).
- Greenhost: IPv4/IPv6, private network, firewall, API; how to obtain the DPA.
- Cyso: DBaaS version, role model, superuser, CA, price; instance traffic price; ISO 27001 scope.
- Gcore: ownership, US subsidiary, region shown in the price list, volume and IP prices, ISO scope, Terraform provider name.
- For every provider: the TLS key-exchange groups of their TLS-terminating load balancers (none document X25519MLKEM768).

### Verdict per provider for OpenCash

- **TransIP:** a good fit for a small, cheap, Dutch, self-managed setup. Three VPSs, private network, firewall and object storage for about €50 to €75. EU parent (team.blue, Belgium; Hg and CPP as investors). Weak points: no managed PostgreSQL, both locations in the Netherlands, no 24/7 support, community-only Terraform. The second backup copy would have to sit with another provider if "two locations" means two countries.
- **Leaseweb:** cheapest on paper (VPS 4 vCPU/6 GB for €6.27) with strong company-wide ISO 27001 and 24/7 support, and Amsterdam plus Frankfurt. But no managed PostgreSQL, VPS private networking is not confirmed, Frankfurt means a second contract with Leaseweb Deutschland, and the group includes Leaseweb USA, Inc. The NL Public Cloud is about €99 for the same setup. Usable, but the US sister company weighs against it for a project that sells "no US access".
- **Greenhost:** values match (privacy, steward ownership) but it does not meet the requirements: one location, no object storage, no load balancer, no documented private network or DPA, office-hours support, and a customer data breach in April 2026. Not suitable.
- **Cyso:** the best functional match among the Dutch providers: OpenStack with private networks, security groups, Octavia TCP load balancer, S3 object storage with Object Lock, and two regions (Amsterdam and Frankfurt) in one account, for about €68. Dutch-owned, ISO 27001, NEN 7510, SOC 2. Managed PostgreSQL is a beta without a version or role model, so run PostgreSQL 18 on an instance. Support is office hours. The strongest candidate here if self-managed PostgreSQL is acceptable.
- **Gcore:** competitively priced with dedicated vCPUs, free egress and many EU regions, but the managed PostgreSQL is a beta capped at PostgreSQL 15, ownership is opaque, the MSA allows transfers outside the EEA, and there were several regional outages in 2024 to 2026. Not recommended for tenant bookkeeping data.

---

## Appendix B: France and Germany

# EU hosting providers for OpenCash: France and Germany

Researched 2026-12-16 from the providers' own pages, with a neutral client
(`opencash-check`) and a headless browser where a page blocked curl. Every claim
carries its URL. "Not verified" means I looked and did not find it on an
official page; it does not mean the feature is absent.

Requirements checked against: one app server that terminates TLS itself
(rustls, X25519MLKEM768), PostgreSQL 18 over `sslmode=verify-full` with our own
`NOBYPASSRLS` app role, a small OpenBao server on a private network, encrypted
backups in two separate EU locations, low cost.

A note on the load balancer for all six: OpenCash terminates TLS in the
binary, so the load balancer only needs plain TCP (layer 4) passthrough. None
of the six documents X25519MLKEM768 on its own TLS-terminating load balancer
(I found no mention of ML-KEM or post-quantum key exchange on any of their
load-balancer pages), so a terminating load balancer should not be used. For a
pilot, no load balancer at all (one server with a public IP) is the simplest
option everywhere.

---

### 1. OVHcloud (France)

**Ownership and CLOUD Act.** European entities are controlled by OVH Groupe
SA, a French company; OVHcloud states it is "CLOUD Act free in Europe"
(https://blog.ovhcloud.com/cloud-data-act/). The US business is a separately
constituted subsidiary that says it complies with CLOUD Act requests
(https://us.ovhcloud.com/legal/faqs/cloud-act/). Material caveat: a Canadian
court (Ontario Court of Justice, 25 Sept 2025) upheld an RCMP production order
directed at OVH Groupe SA and its Canadian subsidiary for data on servers in
France, the UK and Australia, bypassing the MLAT; OVHcloud reports Canadian
authorities filed charges against both entities on 31 July 2026 and that it
will contest them
(https://blog.ovhcloud.com/en/posts/ovhcloud-contests-canadian-production-order-charges/;
coverage https://www.theregister.com/2025/11/27/canada_court_ovh). This shows
foreign-jurisdiction exposure through a non-EU subsidiary even without a US
parent.

**EU locations.** Public Cloud regions include Gravelines (GRA), Strasbourg
(SBG), Roubaix (RBX), Paris 3-AZ (EU-WEST-PAR), Frankfurt (DE), Warsaw (WAW),
Milan 3-AZ (EU-SOUTH-MIL) and London (UK), as listed in the database backup
location table (https://docs.ovhcloud.com/en/guides/public-cloud/databases/backups).
Two separate EU locations: yes.

**Network, backups, storage, API.**
- Private network (vRack): "Private networks are free to create and use"
  (https://www.ovhcloud.com/en-ie/public-cloud/prices/).
- Volume snapshots ~€0.043/GB/month; volume backups are stored on Object
  Storage (same page).
- Object Storage (S3): One Zone Standard ~€0.0071/GiB/month, Multi-Zone
  Standard ~€0.0140/GiB/month, ingress and egress listed as free (same page).
  250 GiB One Zone is about €1.77/month.
- VPS: weekly backup included, "replicated three times within the same
  datacenter"; premium daily backup from €1.10/month; snapshots from
  €0.30/month (https://www.ovhcloud.com/en-ie/vps/).
- API and Terraform: OVHcloud API (EU endpoint) is used throughout the docs;
  the docs reference Terraform for load balancer health monitors
  (https://docs.ovhcloud.com/en/llms/public-cloud-network-load-balancer/llms.txt).
- Firewall: not checked in detail.

**Managed PostgreSQL (Public Cloud Databases).**
- PostgreSQL 15, 16, 17 and **18** supported
  (https://docs.ovhcloud.com/en/guides/public-cloud/databases/postgresql-capabilities).
- Admin user `avnadmin` is `LOGIN NOSUPERUSER INHERIT CREATEDB CREATEROLE
  REPLICATION`; no BYPASSRLS listed; "It is not a superuser"; roles are created
  in plain SQL
  (https://docs.ovhcloud.com/en/guides/public-cloud/databases/postgresql-users-roles-grants).
  So `CREATE ROLE opencash LOGIN NOSUPERUSER NOBYPASSRLS` works.
- TLS: project CA downloadable from console/API; the guide shows
  `sslmode=verify-full&sslrootcert=ca.pem`
  (https://docs.ovhcloud.com/en/guides/public-cloud/databases/postgresql-secure-connection-tls).
- Backups: PITR on object storage, continuous, RPO "few minutes", encrypted,
  on-site plus off-site in another region; two backup regions configurable,
  e.g. `["GRA","DE"]`. Retention: Essential/Discovery 2 days,
  Business/Production 14, Enterprise/Advanced 30
  (https://docs.ovhcloud.com/en/guides/public-cloud/databases/backups;
  capabilities page above).
- Private network (vRack) supported for all plans (capabilities page).
- Smallest price: Essential DB1-4 (2 vCore, 4 GB) ~€54.46/month; Discovery
  B3-4 (1 vCore, 4 GB) ~€62.44/month
  (https://www.ovhcloud.com/en-ie/public-cloud/prices/). The 2-day retention
  on the cheapest plans is short; Business is two nodes and costs more.

**DPA and certifications.** Data Processing Agreement PDF:
https://contract.eu.ovhapis.com/1.0/pdf/OVH_Data_Protection_Agreement-ie.pdf
(linked from https://www.ovhcloud.com/en-ie/terms-and-conditions/contracts/).
Compliance page lists ISO 27001/27017/27018, ISO 27701, SOC 1/2/3, ANSSI
SecNumCloud (for specific qualified offers), HDS, PCI DSS, C5
(https://www.ovhcloud.com/en-ie/compliance/). Exact ISO scope per product: not
verified.

**Prices (EUR/month excl. VAT, Ireland/EUR site).**
- Public Cloud d2-4: 2 vCPU, 4 GB, 50 GB, €11.44; d2-2: 1 vCPU, 2 GB, €5.71;
  b3-8: 2 vCPU, 8 GB, €31.77 on a 12-month plan; traffic in/out included
  (https://www.ovhcloud.com/en-ie/public-cloud/prices/). Whether d2 vCPUs are
  shared: not stated on the page I read (d2 is the "Discovery" range).
- VPS-1: 2 vCores, 4 GB, 40 GB NVMe, "from €3.81", unlimited traffic, 500 Mbps;
  "from" suggests a commitment discount, not verified
  (https://www.ovhcloud.com/en-ie/vps/).
- Floating IP ~€0.043/hour equivalent shown; IPv6 "compatible" on VPS.
- Starting setup estimate: app d2-4 €11.44 + DB d2-4 €11.44 (self-run PG) or
  managed DB1-4 €54.46 + OpenBao d2-2 €5.71 + 250 GiB object storage in a
  second region ~€1.77 = **~€30/month self-managed, ~€73 with managed PG**.
  With VPS instead of Public Cloud: ~€12 but VPS lacks vRack in Local Zones
  and I did not verify vRack for regular VPS.

**Load balancer.** Octavia-based; listener protocols HTTP, HTTPS, TCP, UDP,
SCTP; TCP listener to TCP pool supported, PROXY/PROXYv2 pools available
(https://docs.ovhcloud.com/en/guides/public-cloud/network-services/load-balancer-concepts.md).
Size S ~€6.06/month (prices page). TLS termination uses `TERMINATED_HTTPS`;
PQ key exchange not documented.

**Support and track record.** Standard and Premium levels selectable in the
control panel; English and French 24/7
(https://www.ovhcloud.com/en-ie/support-levels/). The 10 March 2021 fire
destroyed SBG2 and damaged SBG1; OVHcloud's newsroom page
(https://corporate.ovhcloud.com/nl/newsroom/news/informations-site-strasbourg/);
the Bas-Rhin fire service report (March 2022) blamed an electrical inverter
and the absence of automatic extinguishing
(https://www.theregister.com/2022/03/22/ovhcloud_fire_datacenter_report/).
Customers who kept backups in the same site lost data; a reason to keep the
second backup copy in another region.

---

### 2. Scaleway (France)

**Ownership and CLOUD Act.** "A subsidiary of the iliad Group", operating in
France, Poland, Italy and the Netherlands (https://www.scaleway.com/en/about-us/).
Scaleway says it is "Free from the US CLOUD Act"
(https://www.scaleway.com/en/security-and-compliance/). I found no US parent;
iliad's own non-EU exposure not checked.

**EU locations.** Private networks span "PAR-AMS-WAW" (Paris, Amsterdam,
Warsaw) (https://www.scaleway.com/en/pricing/network/); new Italy region
announced (about-us page). Two separate EU locations: yes.

**Network, backups, storage, API.**
- VPC private networks for instances: free, unlimited traffic (network pricing
  page). Public IPv4 €0.005/hour (~€3.65/month) and excluded from instance
  list prices; IPv6 included
  (https://www.scaleway.com/en/pricing/virtual-instances/).
- Object Storage Paris: One Zone €0.00803/GB/month, Multi-AZ €0.01606, Glacier
  €0.00246; egress 75 GB free then €0.01/GB
  (https://www.scaleway.com/en/pricing/storage/). Prices for Amsterdam and
  Warsaw not read (region selector).
- Terraform provider: scaleway/scaleway (linked from
  https://raw.githubusercontent.com/scaleway/docs-content/main/pages/managed-databases-for-postgresql-and-mysql/api-cli/advanced-user-permissions.mdx).

**Managed PostgreSQL.**
- Versions: the official version page lists PostgreSQL 17 and 16 only
  (validated 2026-12-03); **PostgreSQL 18 not documented**
  (https://raw.githubusercontent.com/scaleway/docs-content/main/pages/managed-databases-for-postgresql-and-mysql/reference-content/pg-version-updates.mdx).
- Roles: admin users can create databases and users; on non-managed logical
  databases (created by SQL) `BYPASSRLS` and `GRANT CONNECT` are allowed and
  you manage permissions in SQL (advanced-user-permissions page above).
  Whether the admin is a superuser: not stated; the page implies not. A
  NOBYPASSRLS app role is possible.
- TLS: per-instance certificate; `verify-full` supported for certificates
  created or renewed after 1 Feb 2023
  (https://raw.githubusercontent.com/scaleway/docs-content/main/pages/managed-databases-for-postgresql-and-mysql/api-cli/verify-ca-postgresql.mdx).
- Backups: autobackup daily, kept 7 days by default; backup region,
  frequency and retention selectable; backups can be stored in another region;
  **"Logical backup encryption is not currently available"**; snapshots stay
  in the same location
  (https://raw.githubusercontent.com/scaleway/docs-content/main/pages/managed-databases-for-postgresql-and-mysql/how-to/manage-backups.mdx,
  .../concepts.mdx). PITR: not documented.
- Smallest: DB-DEV-S (2 vCPU, 2 GB) €0.0156/hour (~€11.39/month); DB-PLAY2-NANO
  (2 vCPU, 4 GB) €0.0432/hour (~€31.54); block storage €0.0993/GB/month;
  backups €0.03/GB/month
  (https://www.scaleway.com/en/pricing/managed-databases/).

**DPA and certifications.** DPA on https://www.scaleway.com/en/contracts/.
ISO/IEC 27001:2022 and HDS; SecNumCloud "ongoing", not granted
(https://www.scaleway.com/en/security-and-compliance/; support page says the
same). ISO scope: not verified.

**Prices (EUR/month excl. VAT, ~730 h).**
- PLAY2-NANO 2 vCPU / 4 GB ~€20.10; DEV1-M 3 vCPU / 4 GB ~€14.74; DEV1-S 2 vCPU /
  2 GB ~€6.55; STARDUST1-S ~€0.43; BASIC3-X2C-4G 2 vCPU / 4 GB ~€28.79;
  POP2-2C-8G 2 vCPU / 8 GB ~€53.65 (dedicated). Egress included; storage and
  IPv4 extra (https://www.scaleway.com/en/pricing/virtual-instances/).
  Development (DEV1, PLAY2, STARDUST) is the shared-vCPU class; which classes
  are shared is shown by a toggle I could not read row by row, so treat this
  as likely, not verified. No minimum term; Savings Plans up to 25% off.
- Estimate: app DEV1-M €14.74 + DB DEV1-M €14.74 (self-run PG18) + OpenBao
  DEV1-S €6.55 + 2 IPv4 ~€7.30 + block storage + 250 GB One Zone object storage
  in AMS or WAW ~€2 = **~€46/month** before block storage.

**Load balancer.** LB-S €0.023/hour (~€16.79); SSL passthrough documented: TCP
backend with TLS toggle off
(https://raw.githubusercontent.com/scaleway/docs-content/main/pages/load-balancer/reference-content/ssl-bridging-offloading-passthrough.mdx).
PQ on offload: not documented.

**Support and track record.** Basic free (24/7 tickets, P1 IRT 8 h); Advanced
€50/month (2 h); Business €250; Enterprise €990
(https://www.scaleway.com/en/support/). Incidents: FR-PAR-1 VPC loss for ~25%
of hypervisors on 18 Oct 2024
(https://www.scaleway.com/en/blog/update-fr-par-vpc-incident/); public
connectivity and Object Storage disruption on 10 Mar 2025; fr-par IPAM/VPC
failure in Nov 2025; a power failure at the FR-PAR-2 datacentre in May 2026
(status pages at https://status.scaleway.com/; durations from third-party
trackers, not verified).

---

### 3. IONOS (Germany)

**Ownership and CLOUD Act.** IONOS Group SE (Montabaur), listed; shareholder
structure as of 30 June 2024: United Internet 63.8%, Warburg Pincus 21.2%
(US private equity), free float 14.6%
(https://www.ionos-group.com/investor-relations/share/details-on-the-share.html).
IONOS sells in the US through the US site (https://www.ionos.com/) and runs
cloud in Newark/Lenexa (cubes page and object storage endpoints below), so a
US subsidiary exists; its CLOUD Act position for EU data: not verified. The
cloud contract party is IONOS Cloud GmbH, B2B only, prices excl. VAT
(https://cloud.ionos.de/managed/postgresql).

**EU locations.** IONOS Cloud object storage regions: Frankfurt
(eu-central-1/-4), Berlin (eu-central-2/-3), Logroño Spain (eu-south-2)
(https://docs.ionos.com/cloud/backup-and-storage/ionos-object-storage/endpoints.md).
DBaaS in "nine regions" (features page below). Two EU locations: yes.

**Network, backups, storage, API.**
- Private LAN in the Data Center Designer; VPS page lists private network,
  firewall, load balancer, IPv4/IPv6 dual stack, server images as
  point-in-time snapshots, Acronis backup from €0.06/GB/month
  (https://www.ionos.de/server/vps).
- Object Storage €0.007/GB per 30 days (https://cloud.ionos.de/storage/object-storage);
  bucket replication to another location supported
  (https://docs.ionos.com/cloud/backup-and-storage/ionos-object-storage/object-storage-faqs.md).
- Terraform: docs section https://docs.ionos.com/cloud/tools-terraform/llms.txt.

**Managed PostgreSQL (DBaaS).**
- PostgreSQL 14, 15, 16, 17 and **18**
  (https://docs.ionos.com/cloud/databases/postgresql/overview/features-benefits.md).
- Initial user "is no superuser ... It only has CREATEDB and CREATEROLE, but not
  SUPERUSER, REPLICATION or BYPASSRLS"; further roles are created in SQL
  (https://docs.ionos.com/cloud/databases/postgresql/api/v1-api/create-a-database.md).
  Exactly what OpenCash needs.
- TLS: "Client connections are TLS-encrypted with SCRAM-SHA-256" (features
  page). CA download and `verify-full`: **not verified**; must be tested
  before choosing.
- Backups: base backup daily plus continuous WAL (v2: uploaded every 5 min),
  PITR, retention 1 to 365 days in v2, encrypted, stored in object storage;
  backup location selectable and "separate from your cluster region"
  (https://docs.ionos.com/cloud/databases/postgresql/overview/backup-recovery-and-migration.md).
  The limitations page still says backups are "limited to the last 7 days"
  (https://docs.ionos.com/cloud/databases/postgresql/overview/limitations.md);
  the docs contradict each other.
- Price of smallest plan: **not verified** (price page did not render the
  DBaaS table).

**DPA and certifications.** BSI C5 attestation for Compute Engine, Cloud Cubes
and S3 Object Storage (Nov 2023)
(https://ionos-group.com/investor-relations/publications/announcements/ionos-receives-c5-certification-for-compute-engine-cloud-cubes-and-s3-object-storage.html);
ISO 27001 on the basis of IT-Grundschutz, BSI-IGZ-0543-2022
(https://www.bsi.bund.de/SharedDocs/Zertifikate_GS_ISO27001/Abgeschlossen/BSI-IGZ-0543-2022.html).
Whether DBaaS is in scope: not verified. DPA: VPS page says an
Auftragsverarbeitung contract is concluded in the Control Center
(https://www.ionos.de/server/vps); the IONOS Cloud terms mention a
"Datenschutzpaket" (https://cloud.ionos.de/terms-gtc/terms-enterprise-cloud/enterprise-terms).
Note those terms state IONOS Cloud "can technically view the VDC at any
time" (same page); envelope encryption in the app covers this.

**Prices.**
- Cloud Cubes (excl. VAT, per 30 days, billed per minute, no minimum term):
  Basic Cube XS 1 vCPU / 2 GB / 60 GB €5.04; Basic Cube S 2 vCPU / 4 GB /
  120 GB €9.36; Basic Cube M 4 vCPU / 8 GB €17.28
  (https://cloud.ionos.de/compute/cloud-cubes). Shared or dedicated: not
  stated on that page; Compute Engine advertises dedicated cores.
- VPS (incl. 19% VAT, monthly cancellable, €10 setup): VPS M+ 2 vCores / 4 GB /
  120 GB €12; VPS S+ 1 vCore / 2 GB €5; unlimited traffic up to 1 Gbit/s
  (https://www.ionos.de/server/vps).
- Estimate (Cubes): app Cube S €9.36 + DB Cube S €9.36 (self-run PG18) +
  OpenBao Cube XS €5.04 + 250 GB object storage in Berlin €1.75 = **~€25.50
  per 30 days** plus IPs (IP price not verified). Managed DBaaS price unknown.

**Load balancer.** Managed Network Load Balancer is layer 4 TCP
(https://docs.ionos.com/cloud/network-services/llms.txt); TCP passthrough
works. PQ on the Application LB: not documented.

**Support and track record.** VPS: "24/7 Experten-Support mit persönlichem
Berater" (https://www.ionos.de/server/vps). Recent cloud incidents: Frankfurt
S3 latency from about 24 Aug to 3 Sept 2026, cause a QoS software bug
(https://status.ionos.cloud/incidents/gbwl986s8ssy, details via a tracker);
Kubernetes control-plane degradation in Frankfurt from 15 May 2026
(https://status.ionos.cloud/incidents/2r8lz2qzw4b6).

---

### 4. netcup (Germany)

**Ownership and CLOUD Act.** netcup GmbH, Karlsruhe, HRB 705547 Mannheim
(https://www.netcup.com/en/contact/legal-notice); "Since 2016 ... part of the
Anexia group" (Austria) (https://www.netcup.com/en/about-netcup). Anexia's
ultimate owners: not verified. netcup also runs a US location (Manassas),
see below; whether through a US entity: not verified.

**Locations.** Vienna, Nuremberg, Amsterdam, Manassas (USA), Singapore, plus
"No preference Europe" (https://www.netcup.com/en/server/vps). Two EU
locations: yes, for servers.

**Network, backups, storage, API.**
- Cloud vLAN (private network); free tier "Cloud vLAN Free 100 Mbit/s"; vLAN
  must be at the same location as the server; firewall is free but does not
  filter vLAN traffic (https://www.netcup.com/en/helpcenter/documentation/server/vlan,
  https://www.netcup.com/en/helpcenter/documentation/server/firewall).
- Automatic backups: daily, last 7 kept, AES-256, on a separate physical
  system; Storage Space (NFS) is "not an offsite backup" and may be at the
  same site (https://www.netcup.com/en/storage-and-backup-solutions/automatic-backups,
  https://www.netcup.com/en/storage-and-backup-solutions/storage-space).
- **No S3 object storage** found; Storage Space is NFS only (250 GB €6.08,
  storage-space page).
- API: "Remote console, DVD drive, API" on product pages; Terraform: not
  verified.

**Managed PostgreSQL.** None found. Run PostgreSQL 18 yourself.

**DPA and certifications.** ISO 27001 since 2023, TÜV Nord; scope lists
vServer and others (https://www.netcup.com/en/about-netcup/certifications).
Also ISO 9001, 14001, 27701. DPA page: not verified (data privacy page
https://www.netcup.com/en/contact/data-privacy not read in full).

**Prices (shown incl. 19% VAT for Germany).**
- VPS 500 G12.5: 2 vCore (shared), 4 GB, 64 GB, €8.26 on a 12-month term
  (€9.50 is the other price shown, probably the 1-month term); terms 1, 12 or 24
  months (https://www.netcup.com/en/server/vps).
- RS 500 G12.5: 2 dedicated cores, 4 GB, 64 GB NVMe, €12.93 (12-month)
  (https://www.netcup.com/en/server/root-server).
- IPv4 and IPv6 or IPv6-only or vLAN-only configurations (VPS page).
- Estimate: app RS 500 €12.93 + DB RS 500 €12.93 + OpenBao VPS 500 €8.26 =
  **~€34/month incl. VAT (~€29 excl.)**; offsite backups need a second
  provider.

**Load balancer.** No managed load balancer found.

**Support and track record.** Phone Mon to Fri 9:00 to 17:00; tickets;
chatbot 24/7 (https://www.netcup.com/en/helpcenter/support). Incidents seen
only on third-party trackers (Feb 2024 network outage per borncity.com;
Nuremberg network degradation March 2026 per pingoru.io); official history
not verified.

---

### 5. Contabo (Germany)

**Ownership and CLOUD Act.** Contabo GmbH, Munich
(https://contabo.com/en/about-us/). KKR (US investment firm) acquired a
majority stake in June 2022, Oakley Capital kept a minority
(https://www.kkr.com/content/dam/kkr/country-sites/de/press-release/20220608-pressemitteilung-kkr-erwirbt-mehrheitsbeteiligung-am-globalen-cloud-infrastruktur-und-hosting-anbieter-contabo.pdf).
Contabo also runs US data centres (about-us page). A US-controlled owner plus
US operations is the weakest CLOUD Act position of the six; whether Contabo
GmbH itself is reachable has not been tested in court as far as I found.

**Locations.** "Europe ... from 5 Data Centers in Germany"; UK from Portsmouth
(https://contabo.com/en/locations/). Object storage: three regions, one per
continent (Europe, US, Asia) (https://contabo.com/en/object-storage/), so
**no second EU object-storage location**.

**Network, backups, storage.** Private Networking add-on €2.73/month per Cloud
VPS (https://contabo.com/pt/private-networking/). Auto Backup add-on and 1 to 3
snapshots per plan (https://contabo.com/en/vps/). Object storage "from €2.49"
(DE VAT setting) / €3.01 (NL VAT), S3 API, traffic included (object storage
page); included capacity at that price not verified. Managed load balancer
and managed database: none found.

**DPA and certifications.** Terms: Contabo acts as processor under GDPR
art. 28 once the customer concludes the data-processing agreement in the
customer portal (https://contabo.com/en/legal/terms-and-conditions/). ISO
27001: not verified.

**Prices (excl. VAT).** Cloud VPS 4: 4 vCPU, 8 GB, 100 GB SSD, **€5.76 for
the first 24 months**, then higher (€6.40 shown as list price); no setup fee;
unlimited traffic; smallest plan, no 2 vCPU option
(https://contabo.com/en/vps/). Estimate: 3 × Cloud VPS 4 €17.28 + private
networking 3 × €2.73 = **~€25.50/month**, but the second backup location must
be elsewhere.

**Support and track record.** Nuremberg data centre outage on 2 Sept 2024:
all VPS, dedicated and object storage in Nuremberg down, plus the control
panel and phone and e-mail support, cooling failure after a grid event;
customers moved to "Hub Europe"
(https://contabo.com/blog/nuremberg-incident-root-cause-analysis/; heise:
https://heise.de/-9855587, several servers down for over a day). Support hours:
not verified.

---

### 6. STACKIT (Germany)

**Ownership and CLOUD Act.** Operated by Schwarz Digits Cloud GmbH & Co. KG,
Bad Friedrichshall, part of Schwarz Digits (Schwarz Group, owner of Lidl and
Kaufland) (https://stackit.com/en/prices/cloud footer). No US parent found.

**EU locations.** Two regions: Germany-South (EU01) and Austria-West (EU02),
three availability zones each (https://stackit.com/en/prices/cloud;
https://docs.stackit.cloud/platform/regions/). Two separate EU locations: yes,
in two countries.

**Network, backups, storage, API.** Price list v1.0.47 (15 Dec 2026)
(https://stackit.com/en/asset/download/37788/file/STACKIT_price_list.pdf.pdf?version=37):
Object Storage Premium EU01 and EU02 ~€0.027/GB/month (€0.0000370/GB/hour);
public IPv4 €2.92/month (EU01); Server Backup Management €4.61/server/month.
Private networks exist (Network Area); price and egress pricing not verified.
Terraform and CLI are referenced for PostgreSQL Flex API v3
(https://docs.stackit.cloud/products/databases/postgresql-flex/reference/lifecycle/).

**Managed PostgreSQL (PostgreSQL Flex).**
- Versions 14 to 17 GA; **18 in Beta** since September 2026
  (https://docs.stackit.cloud/products/databases/postgresql-flex/reference/lifecycle/).
- Users get roles `login`, `createdb`, `createrole` (API v3); no superuser or
  bypassrls role offered
  (https://docs.stackit.cloud/products/databases/postgresql-flex/how-tos/create-and-manage-users-for-postgresql-flex/).
  A NOBYPASSRLS app role is possible.
- TLS CA and `verify-full`: **not verified** in the docs I read.
- Backups: daily with WAL, PITR via clone to a new instance (no in-place
  restore) (https://docs.stackit.cloud/products/databases/postgresql-flex/how-tos/backup-and-clone-postgresql-flex/).
  Backup location in another region: not verified.
- Smallest: PostgreSQL-Flex-2.4-Single-EU01 (2 vCPU, 4 GB) €90.71/month plus
  storage (price list).

**DPA and certifications.** DPA PDF:
https://stackit.com/en/asset/download/34534/file/STACKIT_data_processing_agreement.pdf?version=12.
C5 Type 2 and ISO 27001 (ISMS and IT-Grundschutz) listed at
https://stackit.com/en/why-stackit/benefits/certificates; the IT-Grundschutz
certificate covers IaaS/PaaS (compute, network, block and object storage);
scope for PostgreSQL Flex not verified.

**Prices (excl. VAT, price list v1.0.47).** c1.2 2 vCPU / 4 GB €43.67;
g1.2 2 vCPU / 8 GB €54.59; t1.2 1 vCPU / 1 GB €3.92; t1.1 1 vCPU / 0.5 GB €2.19.
Shared vs dedicated: not stated in the rows I read. Estimate: app c1.2 €43.67 +
DB c1.2 €43.67 (self-run) + OpenBao t1.2 €3.92 + IPv4 €2.92 + 250 GB object
storage in EU02 ~€7 = **~€101/month**; with PostgreSQL Flex instead ~€148.

**Load balancer.** Essential Network Load Balancer (layer 4) from €9.39/month
(price list); TCP passthrough fits.

**Support and track record.** Support plans: https://stackit.com/en/support
(not read in detail); phone 07132-30-474747 (site footer). Major eu01
disruption 8 to 9 July 2026 triggered by Kubernetes patch day, affecting
compute API, object storage and managed databases; authorisation outage
11 to 12 Nov 2026 (https://status.stackit.cloud/).

---

### Verdicts for OpenCash

- **OVHcloud:** Fits every technical requirement on one provider: managed
  PostgreSQL 18, `avnadmin` without superuser or BYPASSRLS, documented
  `verify-full`, PITR with backups in two regions, free vRack, cheap S3 in a
  second city, TCP load balancer. Cheapest credible managed-PG option
  (~€73/month) or ~€30 self-managed. Risks: the Canadian production-order
  case against OVH Groupe, the 2-day backup retention on the cheapest DB plan,
  and the 2021 fire. Strong candidate.
- **Scaleway:** Good network, cheap compute and object storage, but managed
  PostgreSQL stops at 17, logical backups are not encrypted and PITR is not
  documented. Usable with self-run PostgreSQL 18 (~€46/month); second
  location in Amsterdam or Warsaw. Several fr-par incidents in 2024 to 2026.
- **IONOS:** Managed PostgreSQL 18 with an initial user documented as having
  neither SUPERUSER nor BYPASSRLS, PITR, offsite backup location, C5; cheap
  Cubes (~€25 self-managed). Open points: CA download and `verify-full`, DBaaS
  price, contradictory retention docs, Warburg Pincus minority stake.
  Candidate if `verify-full` checks out.
- **netcup:** Cheap and German, dedicated cores from ~€13, but no managed
  PostgreSQL, no S3 object storage and no managed load balancer; offsite
  backups need a second provider. Fits only if the team runs everything
  itself.
- **Contabo:** Lowest price, but US-controlled owner (KKR), a single EU object
  storage region, a smallest plan of 4 vCPU, no managed database, and the
  Sept 2024 Nuremberg outage. Not recommended for a ledger with personal data.
- **STACKIT:** Strongest sovereignty story (Schwarz Group, C5 Type 2, two
  regions in two countries), PostgreSQL 18 only in Beta, `verify-full` not
  documented, and the most expensive (~€100/month self-managed, ~€150 with
  managed PG). Too costly for a donation-funded pilot; worth a second look at
  a few hundred verenigingen.

---

## Appendix C: Exoscale, Infomaniak, Elastx, T Cloud Public

# EU cloud providers for OpenCash: Exoscale, Infomaniak, Elastx, Open Telekom Cloud (T Cloud Public)

Researched 2026-12-16 from each provider's own pages, docs and legal documents. Every claim carries its URL. "Not verified" means I looked and found no official statement.

Conventions used in this file:

- Monthly prices are hourly list prices x 730 h, excl. VAT, unless the provider states a monthly price.
- Currency conversion uses the ECB reference rates of 2026-12-15: 1 EUR = 11.3465 SEK, 1 EUR = 0.9321 CHF (https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml).
- "Our setup" means: app server about 2 vCPU / 4 GB, a database (managed, or a VM of about 2 vCPU / 4 GB), a small OpenBao VM (1 to 2 vCPU, 1 to 2 GB), and 100 to 250 GB object storage in a second location.

A fact that holds for all four: `CREATE ROLE opencash LOGIN NOSUPERUSER NOBYPASSRLS` only needs `CREATEROLE`. A role without `BYPASSRLS` is the PostgreSQL default, so the check that matters per provider is whether the admin account has `CREATEROLE`. Whether the admin account itself has `BYPASSRLS` only matters if the app ever connects as that account, which it must not.

Switzerland and the GDPR: Switzerland is not in the EU or EEA, but the European Commission lists Switzerland under its adequacy decisions (https://commission.europa.eu/law/law-topic/data-protection/international-dimension-data-protection/adequacy-decisions_en), and on 15 January 2024 it published the first review of the eleven decisions adopted under Directive 95/46/EC, which include Switzerland (same page). A transfer of personal data from a Dutch controller to a Swiss processor therefore rests on GDPR art. 45 and needs no standard contractual clauses. It is still a transfer outside the EU, which matters if OpenCash's own policy (the verwerkersovereenkomst, the sub-processor list) promises "EU only".

---

### 1. Exoscale (Akenes SA, Lausanne; part of A1 Digital / A1 Telekom Austria Group)

### 1.1 Ownership and CLOUD Act exposure

- Exoscale is a trademark of Akenes SA, "a private company founded in 2011 and headquartered in Switzerland" (https://www.exoscale.com/about/). DPA processor: Akenes SA, Boulevard de Grancy 19A, 1006 Lausanne, CHE-423.524.322 (https://www.exoscale.com/dpa/).
- "Exoscale is a member of A1 Digital International GmbH & Co KG ... A1 Digital is part of A1 Telekom Austria Group ... listed on the Vienna Stock Exchange" (https://www.exoscale.com/about/).
- A1 Group names its core shareholders as América Móvil ("listed on the Mexican Stock Exchange and the NYSE") and ÖBAG, the Austrian state holding (https://a1.group/investor-relations/share/). The current percentages are not in the page text; I did not verify them.
- CLOUD Act: no US parent and no US subsidiary of Exoscale or Akenes found. The ultimate controlling shareholder is a Mexican group listed on the NYSE. Whether that chain gives a US court "possession, custody or control" over Exoscale data is a legal question I could not settle from official sources. Exoscale's DBaaS sub-processor is Aiven Oy, Helsinki, Finland (https://www.exoscale.com/dpa/, section 5.1); I did not check Aiven's own group structure.
- Governing law of the DPA and the terms: Swiss law, courts of the canton of Vaud (https://www.exoscale.com/dpa/ section 12.4; https://www.exoscale.com/terms/ section 14.9).

### 1.2 EU locations

Zones (https://www.exoscale.com/datacenters/, https://community.exoscale.com/llms.txt): DE-FRA-1 Frankfurt, DE-MUC-1 Munich, AT-VIE-1 and AT-VIE-2 Vienna, ES-MAD-1 Madrid, BG-SOF-1 Sofia, HR-ZAG-1 Zagreb (all EU), plus CH-GVA-2 Geneva and CH-DK-2 Zurich (Switzerland).

Two separate EU locations: yes, for example app and database in DE-FRA-1 and backups in DE-MUC-1 or AT-VIE-2. Traffic between zones is free ("Traffic INTERNAL between all zones: FREE", https://www.exoscale.com/pricing/).

### 1.3 Network, firewall, snapshots, object storage, automation

- Private network: VPC with routed subnets and private IPv4, per zone, free of charge (https://www.exoscale.com/pricing/ "VPCs, subnets, routes and private traffic are free of charge"; https://community.exoscale.com/product/networking/vpc/overview/index.md). Available in all zones (https://community.exoscale.com/product/networking/vpc/service-boundaries/limits-and-quotas/index.md).
- Firewall: Security Groups, which also filter VPC traffic (https://community.exoscale.com/product/networking/vpc/overview/index.md).
- Instance snapshots: billed per GiB-hour, "copied outside the compute infrastructure to secondary storage within the same zone" (https://www.exoscale.com/pricing/). So snapshots stay in the zone; a copy in another city must go through object storage.
- Object storage (SOS, S3-compatible), 9 zones; EUR 0.0000275 per GiB-hour = about EUR 0.020 per GiB-month; outbound EUR 0.02/GiB, inbound free (https://www.exoscale.com/pricing/). Live bucket replication to another zone is supported (https://community.exoscale.com/product/storage/object-storage/how-to/replication/index.md). Versioning and object lock (https://community.exoscale.com/llms.txt, "Enable Versioning").
- Automation: Terraform provider `exoscale/exoscale`, API and `exo` CLI (https://community.exoscale.com/reference/terraform/index.md, https://community.exoscale.com/llms.txt).
- vCPUs: instances run "on shared physical infrastructure" (https://community.exoscale.com/product/compute/instances/overview/index.md). Each instance includes one public IPv4 and one IPv6 address free of charge (https://www.exoscale.com/pricing/).

### 1.4 Managed PostgreSQL (Aiven-based DBaaS)

- PostgreSQL 18: yes. "Major versions 15, 16, 17 and 18 are available, and new services run 18" (https://community.exoscale.com/product/dbaas/service-specific/postgresql/overview/index.md).
- Admin user `avnadmin`: "not a superuser. It has CREATEDB, CREATEROLE, REPLICATION and BYPASSRLS" (https://community.exoscale.com/product/dbaas/service-specific/postgresql/how-to/manage-users-and-databases/index.md). A user made with `exo dbaas user create` "gets LOGIN and a generated password, and no other attribute" (same page). So `CREATE ROLE opencash LOGIN NOSUPERUSER NOBYPASSRLS` works; the app must never use `avnadmin`. `avnadmin` is a member (`inherit,set`) of every role it creates in SQL (same page), so it can act as the app role. Table owners need `FORCE ROW LEVEL SECURITY` if migrations run as `avnadmin`.
- TLS: TLS only (1.2 and 1.3). The generated URI uses `sslmode=require`; for production the docs tell you to use `verify-full` with the organisation CA from `exo dbaas ca-certificate -z ZONE` (https://community.exoscale.com/product/dbaas/service-specific/postgresql/overview/security/index.md, https://community.exoscale.com/product/dbaas/service-specific/postgresql/how-to/connect-with-psql/index.md). No statement about ML-KEM hybrid key exchange on the database endpoint: not verified.
- Network access: public endpoint behind a per-service IP filter (https://community.exoscale.com/product/dbaas/service-specific/postgresql/how-to/restrict-connections/index.md). I found no documented way to attach the DBaaS service to a VPC: not verified.
- Backups and PITR: daily base backup plus continuous WAL; Hobbyist keeps 2 (1 day), Startup 3 (2 days), Business 15 (14 days), Premium 31 (30 days). Recovery creates a new service (fork); "Hobbyist services cannot be forked", so Hobbyist has no usable PITR. Backups are encrypted, kept in Object Storage in the zone's country and cannot be downloaded; use `pg_dump` for your own copy (https://community.exoscale.com/product/dbaas/service-specific/postgresql/overview/backups-and-pitr/index.md, https://community.exoscale.com/product/dbaas/service-specific/postgresql/overview/security/index.md, https://community.exoscale.com/product/dbaas/service-specific/postgresql/service-boundaries/limits-and-quotas/index.md).
- Prices (https://www.exoscale.com/pricing/): Hobbyist-2 (2 GB RAM, 2 CPU, 2 GB volume, 25 connections) EUR 0.05811/h = EUR 42.42/month; Startup-4 (4 GB, 2 CPU, 80 GB, 1 node) EUR 0.13679/h = EUR 99.86/month; Business-4 (2 nodes) EUR 0.26771/h = EUR 195.43/month.

### 1.5 DPA, certifications

- DPA: https://www.exoscale.com/dpa/ (applicable from 5 May 2025). Transfers only within Switzerland, the EU, the EEA or adequate countries, otherwise SCCs (section 11.1).
- Certifications listed: ISO/IEC 27001:2022, 27017, 27018, BSI C5, SOC 2, HDS, CSA STAR, TISAX; GDPR and Swiss FADP (https://www.exoscale.com/compliance/). Scope of the ISO 27001 certificate: in the compliance centre behind a login, not verified.

### 1.6 Prices for our setup (EUR/month, excl. VAT, 730 h)

| Item | Choice | EUR/month |
|---|---|---|
| App server | Standard Medium, 4 GB / 2 cores, EUR 0.04666/h, + 50 GB local disk at EUR 0.00014/GiB-h | 34.06 + 5.11 = 39.17 |
| Database, self-managed VM | Standard Medium + 100 GB disk | 34.06 + 10.22 = 44.28 |
| Database, managed | Startup-4 (only plan with PITR at this size) | 99.86 |
| OpenBao | Standard Tiny, 1 GB / 1 core, EUR 0.01458/h, + 10 GB | 10.64 + 1.02 = 11.66 |
| Object storage, 250 GB in a second zone | SOS | 5.02 (100 GB: 2.01) |
| Total, self-managed DB | | about 100 |
| Total, managed DB | | about 156 |

Traffic: 1 TiB/month free per instance, then EUR 0.02/GiB; inbound and inter-zone free (https://www.exoscale.com/pricing/). IPv4 and IPv6 included per instance. Paid support (Starter, EUR 50/month) is optional.

### 1.7 Load balancer

Network Load Balancer, Layer 4 (TCP/UDP) only, targets Instance Pools, EUR 0.03472/h = EUR 25.35/month for IPv4 (https://community.exoscale.com/product/networking/nlb/overview/index.md, https://www.exoscale.com/pricing/). It does not terminate TLS, so the Rust app keeps its own X25519MLKEM768 handshake. Exoscale offers no TLS-terminating load balancer in the pages I read.

### 1.8 Support and track record

- Support plans: Built-In (free, ticket, best effort, office hours), Starter EUR 50/month (2 h response, office hours), Pro EUR 500/month (1 h, phone, extended hours), Enterprise (30 min, 24/7) (https://www.exoscale.com/support/).
- Status page: https://exoscalestatus.com/ ; incident history https://exoscalestatus.com/incidents lists for example "[API] Increased Error Rates and Latencies" on 2026-10-06, 2026-10-08 and 2026-10-09, and many planned network maintenances.
- A zone-wide outage of BG-SOF-1 of about 50 minutes on 2026-05-04 (core switch misconfiguration) appears only in third-party status mirrors (https://pingoru.io/providers/exoscale/incidents/1991349); I could not open the post-mortem on Exoscale's own status page, so not verified.

---

### 2. Infomaniak (Infomaniak Network SA, Geneva)

### 2.1 Ownership and CLOUD Act exposure

- Swiss company, headquarters Geneva, branch in Zurich; "100% of our staff work in Switzerland" (https://www.infomaniak.com/en/about). Owned by its founders and employees, with the Infomaniak Foundation as "major shareholder serving the public interest" (https://www.infomaniak.com/en/about; https://www.infomaniak.com/en/hosting/public-cloud "wholly owned by its founders and employees").
- CLOUD Act: no US parent or US subsidiary found. Lowest exposure of the four on ownership.

### 2.2 Locations

- "We own and operate all of our data centers, all of which are located exclusively in Switzerland" (https://www.infomaniak.com/en/infrastructures/datacenters).
- Object storage regions: gva1 (Geneva Datacenter 3) and gva2 (Geneva Datacenter 4) (https://docs.infomaniak.cloud/s3aas/).
- No EU location. Two separate EU locations: no. Two Swiss data centres in the same city: yes. A second-city or EU backup copy would need another provider.
- The GDPR page promises to "store your data in our data centers based exclusively in Switzerland" (https://www.infomaniak.com/en/legal/general-data-protection-regulation). The Swiss adequacy decision covers the transfer (see the top of this file).

### 2.3 Network, firewall, snapshots, object storage, automation

- OpenStack Public Cloud: private networks, routers, security groups, network sharing (https://docs.infomaniak.cloud/network/networks/, https://docs.infomaniak.cloud/network/security_groups/). On `ext-net1` each VM gets a public IPv4 "which incurs charges" and a public IPv6 "free of charge" (https://docs.infomaniak.cloud/network/networks/).
- Snapshots and backups: "There is no integrated automated backup"; backups and snapshots are images "stored on our cold storage" (https://docs.infomaniak.cloud/block_storage/backups/). Location of that storage beyond "Switzerland": not verified.
- Object storage (Ceph, S3): Object Lock (COMPLIANCE mode), versioning, SSE-C; multi-site replication serves data only if the primary zone fails (https://docs.infomaniak.cloud/s3aas/, https://docs.infomaniak.cloud/s3aas/features/). Price EUR 0.000013/GB-h = about EUR 0.0095/GB-month; outbound free for the first 10 TB per month (https://www.infomaniak.com/en/hosting/public-cloud/prices).
- Automation: OpenStack API, Terraform with the OpenStack provider (https://docs.infomaniak.cloud/orchestration/terraform/).
- vCPU type (shared or dedicated) for general instances: not stated on the pages read.

### 2.4 Managed PostgreSQL

- Not available. The Database Service offers MySQL; PostgreSQL is marked "Available soon" (https://www.infomaniak.com/en/hosting/public-cloud/database). The price list shows "Database Service : MySQL" only (https://www.infomaniak.com/en/hosting/public-cloud/prices).
- So PostgreSQL 18, roles, `verify-full` and PITR are all ours to run on a VM.

### 2.5 DPA, certifications

- DPA (PDF): https://www.infomaniak.com/documents/privacy/DPA/Data_Processing_Agreement_(DPA).pdf, linked from https://www.infomaniak.com/en/legal/general-data-protection-regulation.
- ISO 27001:2022 since June 2018, ISO 9001, 14001, 50001, B Corp (https://www.infomaniak.com/en/certifications). Scope: in the downloadable certificate, not verified. No BSI C5, SOC 2 or ISO 27017/27018 listed on that page.

### 2.6 Prices for our setup (EUR/month, excl. VAT)

The price page shows EUR prices "valid until 31 December 2026"; instance prices rise on 1 January 2027 (https://www.infomaniak.com/en/hosting/public-cloud/prices). The 2027 figures come from Infomaniak's FAQ (https://faq.infomaniak.com/2944, page "Public Cloud : comprendre le changement de tarification des instances à compter du 1er janvier 2027"). Billing is per started hour.

| Item | Flavour | 2026 | from 2027 |
|---|---|---|---|
| App server | a2_ram4_disk50_perf1 (2 vCPU, 4 GB, 50 GB) | 0.01261/h = 9.21 | 0.01478/h = 10.79 |
| Database VM | a2_ram4_disk80_perf1 (2 vCPU, 4 GB, 80 GB) | 0.01582/h = 11.55 | 0.01800/h = 13.14 |
| OpenBao | a1_ram2_disk20_perf1 (1 vCPU, 2 GB, 20 GB) | 0.00577/h = 4.21 | 0.00686/h = 5.01 |
| Object storage 250 GB (second Geneva DC, not EU) | | 2.37 | not stated |
| Public IPv4 | "Reserved IPv4" 0.00411/h | 3.00 each | not stated |
| Total (3 VMs, 1 to 3 IPv4) | | about 30 to 36 | about 34 to 40 |

Bandwidth for instances is free (https://www.infomaniak.com/en/hosting/public-cloud/prices). Whether the per-instance IPv4 is billed at the "Reserved IPv4" rate: not verified. Payment by credit card only (same page, FAQ).

### 2.7 Load balancer

OpenStack Octavia (HAProxy); docs cover a "TLS Passthrough loadbalancer" and a "Terminated-TLS loadbalancer" (https://docs.infomaniak.cloud/network/loadbalancers/). Price EUR 0.01234/h = EUR 9.01/month (https://www.infomaniak.com/en/hosting/public-cloud/prices). Use passthrough; post-quantum key exchange on the terminating side: not documented.

### 2.8 Support and track record

- Phone Mon to Fri 9:00 to 18:00, chat Mon to Fri 6:00 to 19:00, e-mail 7 days 6:00 to 21:00, from Geneva and Zurich; 24/7 monitoring (https://www.infomaniak.com/en/support). Paid Premium Support exists (footer link), not examined.
- SLA: instances and load balancers 99.99%, block and object storage 99.90% (https://docs.infomaniak.cloud/compliance/service_levels/).
- Status pages: https://infomaniakstatus.com/en/ and https://status.infomaniak.cloud/. I found no confirmed major Public Cloud outage for 2024 to 2026; undated user reports of disruption in zone DC4-A exist only on third-party pages, not verified.

---

### 3. Elastx (Elastx AB, Stockholm)

### 3.1 Ownership and CLOUD Act exposure

- "Swedish-owned. Data stored in Sweden." and "Swedish jurisdiction and free from the U.S. CLOUD Act" (https://elastx.se/en/trust-center).
- A third-party directory names Sobro (Swedish investment firm) as 53% owner; not on an official page, not verified.
- No US parent found.

### 3.2 Locations

- One compute region, se-sto (Stockholm), three availability zones sto1, sto2, sto3, each a separate data centre, up to 20 km apart (https://elastx.se/en/openstack, https://elastx.se/en/postgresql; status page names them Stockholm South, West, North, https://status.elastx.se/).
- A second region, se-vgo (Västra Götaland), "about 350 km from our se-sto region", in a mountain cavern, runs only "The Vault", an S3 object store with object lock, status "Technical Preview", single AZ (https://elastx.se/en/the-vault).
- Two separate EU locations: yes for backups (Stockholm plus The Vault in se-vgo, still a technical preview); compute only in Stockholm.

### 3.3 Network, firewall, snapshots, object storage, automation

- OpenStack: tenant networks are a shared L2 across the three AZs; security groups filter per port (https://docs.elastx.cloud/docs/openstack-iaas/network/, https://elastx.se/en/openstack).
- Backups: "No backups are configured by default. Backups must be configured by the customer" (https://elastx.se/en/openstack). Volume snapshots priced per GB (same page).
- Object storage: Swift (S3-compatible) in Stockholm, three copies, one per AZ, 0.5475 SEK/GB-month; The Vault in se-vgo 0.35 SEK/GB-month plus 0.11 SEK/GB transferred (https://elastx.se/en/openstack, https://elastx.se/en/the-vault).
- Automation: OpenStack API and Terraform (https://docs.elastx.cloud/docs/openstack-iaas/guides/terraform_backend/); DBaaS has the CCX Terraform provider (https://docs.elastx.cloud/docs/dbaas/guides/terraform-provider/).
- vCPUs: v1 and v2 flavours run on "shared compute nodes", d2/d3 on dedicated nodes (https://elastx.se/en/openstack).

### 3.4 Managed PostgreSQL (CCX by Severalnines)

- PostgreSQL 18: no. Product page lists "14, 15, 16 and 17" (https://elastx.se/en/postgresql); the docs list 14 to 16 (https://docs.elastx.cloud/docs/dbaas/reference/supported-databases/).
- Roles: "PostgreSQL users are created with the following permissions: NOSUPERUSER, CREATEROLE, LOGIN, CREATEDB" (https://docs.elastx.cloud/docs/dbaas/reference/products/postgresql/limitations/). No `BYPASSRLS` on the admin, and `CREATEROLE` lets us create the app role.
- TLS: the connection assistant generates strings with `verifyServerCertificate=true&useSSL=true&requireSSL=true` (https://docs.elastx.cloud/docs/dbaas/guides/database-user-management/). A CA download or `sslmode=verify-full` procedure is not documented publicly: not verified.
- Network access: firewall of trusted source IPs (https://docs.elastx.cloud/docs/dbaas/guides/firewall/). Private-network attachment: not documented.
- Backups and PITR: pg_basebackup, PITR, "1 week retention by default, can be changed", stored in Elastx object storage with three copies over the Stockholm AZs (https://elastx.se/en/postgresql).
- Smallest plan: v2-c2-m4-d60 (2 vCPU, 4 GB, 60 GB) 1 833 SEK/month = EUR 161.55 (https://elastx.se/en/postgresql).

### 3.5 DPA, certifications

- Standard DPA under GDPR art. 28 exists; breach notice within 24 hours (https://elastx.se/en/trust-center). I did not find the DPA document itself on a public URL.
- ISO/IEC 27001:2022, scope "our entire cloud platform with associated services delivered to customers"; ISO 27017, 27018, 14001; independent ISAE 3000 Type II audit (https://elastx.se/en/trust-center). No BSI C5 listed.

### 3.6 Prices for our setup (SEK list prices, EUR at 11.3465, excl. VAT)

From https://elastx.se/en/openstack, https://elastx.se/en/postgresql and https://elastx.se/en/the-vault:

| Item | Flavour | SEK/month | EUR/month |
|---|---|---|---|
| App server | v2-c2-m4-d60 | 634 | 55.88 |
| Database VM | v2-c2-m4-d60 | 634 | 55.88 |
| Database, managed | DBaaS v2-c2-m4-d60, single node | 1 833 | 161.55 |
| OpenBao | v2-c1-m2-d20 (v2-c1-m1-d20: 262 SEK) | 306 | 26.97 |
| Public IPv4 | per address | 58 | 5.11 |
| Backups 250 GB in se-vgo | The Vault | 87.5 | 7.71 |
| Router | price list row "Router 495 SEK"; the calculator row shows "Router 0 SEK" | 0 or 495 | 0 or 43.63 |
| Total, self-managed DB | | | about 152 (196 if the router is billed) |
| Total, managed DB | | | about 257 |

Traffic: 0.5 SEK/GB in and out (about EUR 0.044/GB) (https://elastx.se/en/openstack). 24x7 support, DDoS protection and encryption at rest are included in the prices (same page).

### 3.7 Load balancer

Octavia, redundant active/passive, "L4-L7", SSL termination with certificates in HSM; v1-lb-1 387 SEK/month (EUR 34.11), SSL termination add-on 146 SEK/month (https://elastx.se/en/openstack). An L4 TCP listener (passthrough) is part of Octavia; post-quantum key exchange on termination: not documented.

### 3.8 Support and track record

- 24x7 support in all services; urgent tickets 15 minutes maximum response (https://elastx.se/en/support-sla, https://elastx.se/en/about-us).
- Status page: https://status.elastx.se/ (current state and planned maintenance only; no public history URL found).
- Third-party mirrors report an OpenStack disturbance across all three Stockholm sites on 2026-06-24 lasting about 1 day 22 hours, and DBaaS management degradation from 2026-05-19 to 2026-06-04 (https://pingoru.io/providers/elastx/outage-history). Not verified on Elastx's own pages.

---

### 4. Open Telekom Cloud, renamed T Cloud Public (T-Systems International GmbH; Deutsche Telekom AG)

### 4.1 Ownership and CLOUD Act exposure

- "T Cloud Public is the next evolution of the Open Telekom Cloud" (https://www.open-telekom-cloud.com/en). Contract party: T-Systems International GmbH (DPA, https://www.open-telekom-cloud.com/_Resources/Persistent/8/a/e/e/8aee7408494e57b855d74fa0e311fdd74ea5cdd7/T-Cloud-Public_Supplementary-Terms-and-Conditions_ErgB-AV_TSI_EN.pdf). T-Systems is part of Deutsche Telekom.
- Deutsche Telekom held 52.8% of the capital of T-Mobile US according to its February 2026 release (https://www.telekom.com/en/newsroom/latest-updates/media-information/2026/2/deutsche-telekom-welcomes-t-mobiles-growth-outlook); the Q2 2026 interim report gives other bases (https://report.telekom.com/interim-report-q2-2026/notes/significant-events-and-transactions/other-transactions-that-had-no-effect-on-the-composition-of-the-group.html). Deutsche Telekom thus controls a large US company. T Cloud Public itself states "Access by external governments, including under U.S. legislation such as the Cloud Act, is not possible" (https://www.open-telekom-cloud.com/en/benefits/sovereignty). Of the four, this one has the largest US corporate footprint in its group; whether that creates CLOUD Act reach is a legal question I did not settle.

### 4.2 Locations

- Germany: twin-core data centre in Magdeburg and Biere, 18 km apart; Netherlands: twin-core near Amsterdam (in operation since end of 2020); three AZs per region, six in total (https://www.open-telekom-cloud.com/en/data-security-gdpr-cloud/data-centers). Region codes eu-de and eu-nl; a separate Swiss offer, T Cloud Switzerland (region eu-ch2 in the price API) (same page; https://calculator.otc-service.com/en/open-telekom-price-api/?serviceName%5B0%5D=obs&limitMax=3000).
- Two separate EU locations: yes, eu-de and eu-nl, with cross-region replication for object storage priced at EUR 0.022/GB outbound (price API, OBS).

### 4.3 Network, firewall, snapshots, object storage, automation

- OpenStack-based (VPC, subnets, security groups, EVS volumes). I did not open the VPC docs; standard OpenStack features, not separately verified.
- Object storage (OBS, S3-compatible): eu-nl EUR 0.01694/GB-month, eu-de EUR 0.0242/GB-month, first 5 GB free; outbound to internet from EUR 0.074489/GB after the first GB (price API, https://calculator.otc-service.com/en/open-telekom-price-api/?serviceName%5B0%5D=obs&limitMax=3000, cached 2026-12-03).
- Volumes: EVS High I/O EUR 0.066/GB (eu-de), EUR 0.0594/GB (eu-nl) per month (price API, `serviceName=evs`).
- Automation: Terraform provider `opentelekomcloud` exists (widely used; I did not open its registry page, not verified here); docs are public on GitHub (https://github.com/opentelekomcloud-docs/relational-database-service).
- Whether s3/s9 general-purpose vCPUs are dedicated: not verified.

### 4.4 Managed PostgreSQL (RDS for PostgreSQL)

- PostgreSQL 18: the user guide lists 13 to 18 for single and primary/standby (https://docs.otc.t-systems.com/relational-database-service/umn/, source `umn/source/introduction/db_instance_description/db_engines_and_versions.rst` in https://github.com/opentelekomcloud-docs/relational-database-service, commit of 2026-11-26). The marketing page still shows 12 to 16 (https://www.open-telekom-cloud.com/en/products-services/core-services/relational-database-service). Which regions offer 18: not verified.
- Admin user `root`: "RDS does not provide the super permission for the root user" (FAQ "Why Does the Root User Not Have the Super Permissions?", same GitHub repo `umn/source/faqs/database_permission/...`). Whether `root` has `CREATEROLE` and `BYPASSRLS` on PostgreSQL: not documented in what I read, not verified. Test this before choosing it.
- TLS: SSL is on by default and cannot be disabled; the CA certificate is downloaded from the console; the docs show `sslmode=verify-ca` with a private IP (`configuring_ssl_encryption.rst`, `connecting_to_a_db_instance_through_psql.rst` in the same repo). Whether the server certificate carries a hostname or IP that `verify-full` accepts: not documented, not verified.
- Backups: automatic full plus incremental every five minutes, PITR, retention up to 732 days, manual backups kept until deleted (https://www.open-telekom-cloud.com/en/products-services/core-services/relational-database-service).
- Price of the smallest plan (price API, `serviceName=rds`): RDS PostgreSQL GP 1 vCPU / 2 GB `db.n1.medium.2.pg` eu-de EUR 0.035611/h = EUR 26.00/month; GP 2 vCPU / 4 GB `db.n1.large.2.pg` eu-de EUR 0.113065/h = EUR 82.54; dedicated 2 vCPU / 4 GB `db.c2.large.pg` eu-nl EUR 0.119715/h = EUR 87.39; HA doubles it. Database storage is billed on top; I did not look up that rate.

### 4.5 DPA, certifications

- DPA: "Supplementary Terms and Conditions for Commissioned Processing (ErgB-AV) for T Cloud Public", last revised April 2026, link above. Sub-processors listed are all in the EU (Germany, Hungary, Slovakia, Romania, Spain, Netherlands) (Appendix IV of that PDF).
- Certifications: ISO 27001, ISO 27017, ISO 27018, BSI C5 (Typ 2), SOC 2, TISAX, SGB section 35 (https://www.open-telekom-cloud.com/en/business-navigator/certifications-and-compliance). Scope: not verified.

### 4.6 Prices for our setup (EUR/month, excl. VAT, price API cached 2026-12-03, 730 h)

| Item | Choice | eu-de | eu-nl |
|---|---|---|---|
| App server | s3.large.2 (2 vCPU, 4 GiB) + 40 GB High I/O | 79.05 + 2.64 | 63.24 + 2.38 |
| Database, managed | RDS PG GP 2 vCPU / 4 GB (eu-de) or dedicated (eu-nl), storage extra | 82.54 | 87.39 |
| Database VM | s3.large.2 + 100 GB High I/O | 79.05 + 6.60 | 63.24 + 5.94 |
| OpenBao | s2.medium.2 (1 vCPU, 2 GiB, eu-de) / s3.medium.2 (eu-nl) + 10 GB | 16.40 + 0.66 | 31.62 + 0.59 |
| Elastic IP | EUR 0.0044/h | 3.21 | 3.21 |
| Object storage 250 GB in the other region | OBS | 5.93 (in eu-de) | 4.15 (in eu-nl) |
| Total, managed DB (app eu-de, backups eu-nl) | | about 195 | |
| Total, self-managed DB (all eu-nl, backups eu-de) | | | about 177 |

Outbound internet traffic from EUR 0.074489/GB after the first GB (price API, `serviceName=eip`). A EUR 250 starting credit for bookings until 31 December 2026 is advertised (https://www.open-telekom-cloud.com/en/products-services/core-services/relational-database-service).

### 4.7 Load balancer

Elastic Load Balance with TCP, UDP, HTTP and HTTPS listeners; dedicated load balancers support TLS 1.3 security policies (https://github.com/opentelekomcloud-docs/elastic-load-balancing, `umn/source/advanced_features_of_http_https_listeners/tls_security_policy.rst`). No mention of ML-KEM or X25519MLKEM768, so use a TCP listener (passthrough). Prices: shared ELB EUR 0.04301/h = EUR 31.40/month; dedicated 1 AZ 10 LCU EUR 0.045408/h = EUR 33.15/month (price API, `serviceName=elb`).

### 4.8 Support and track record

- Telephone and e-mail support included, "24 hours a day, seven days a week" (https://www.open-telekom-cloud.com/en/support).
- Status dashboard: https://www.open-telekom-cloud.com/en/products-services/core-services/status-dashboard (the dashboard itself rate-limited my requests).
- No 2024 to 2026 region outage found. Search results point to T-Systems root-cause reports of a network outage on 2017-11-08 and a full outage from 2019-03-30 to 2019-03-31; the report URL on imagefactory.otc.t-systems.com returned 404, so not verified.
- Open question: whether T Cloud Public accepts a vereniging or only companies; the site is aimed at business customers and I found no sign-up rule. Not verified.

---

### 5. Cross-cutting notes for OpenCash

- Post-quantum TLS: none of the four documents X25519MLKEM768 on a load balancer or on a managed PostgreSQL endpoint. All four offer an L4 TCP passthrough load balancer, which keeps the Rust app's own handshake intact. At pilot scale a load balancer is not needed: one app server with its own public IPv4 and IPv6.
- Managed PostgreSQL and PQ TLS on the database link: only self-hosting PostgreSQL lets OpenCash choose the OpenSSL version on the server side. If the hybrid key exchange must also cover the app to database hop, a managed service from these four does not show it.
- Two EU locations for backups: Exoscale (many EU zones, free inter-zone traffic) and T Cloud Public (eu-de and eu-nl) meet it in one account. Elastx meets it only through The Vault, a technical preview. Infomaniak cannot (Switzerland only).

### 6. Verdicts

- **Exoscale:** the best technical fit of the four. EU zones in several cities, free VPC and inter-zone traffic, PostgreSQL 18 managed with a documented non-superuser admin, documented `verify-full` with a downloadable CA, own app role without BYPASSRLS, Terraform, BSI C5 and ISO 27001. Cost about EUR 100/month self-managed or about EUR 156 with Startup-4 managed PostgreSQL (2-day PITR). Drawbacks: Swiss contracting entity under Swiss law, a parent group whose controlling shareholder is NYSE-listed, Aiven as DBaaS sub-processor, office-hours support unless paid.
- **Infomaniak:** cheapest (about EUR 30 to 40/month) and the cleanest ownership, but Switzerland only, so no EU location and no second-city copy; no managed PostgreSQL yet; instance prices rise from 1 January 2027. Fits only if the owner accepts Swiss hosting under the adequacy decision and runs PostgreSQL and backups elsewhere for the EU copy.
- **Elastx:** strong compliance story (Swedish-owned, ISO 27001/27017/27018, 24x7 support with 15-minute urgent response), but compute only in Stockholm, managed PostgreSQL stops at 17, `verify-full` not documented, and it costs about EUR 152 to 196/month self-managed and about EUR 257 managed. The second location for backups is a technical preview. Weak fit on cost and on PostgreSQL 18.
- **Open Telekom Cloud / T Cloud Public:** two EU regions (DE and NL), BSI C5, 24/7 support, a long PITR window and an EU-only sub-processor list, but the most expensive per vCPU (about EUR 177 to 195/month), the largest US footprint in its group (T-Mobile US), unclear PostgreSQL 18 availability per region, and the `root` role's CREATEROLE/BYPASSRLS and `verify-full` support are not documented. Fits an enterprise budget more than a donation-funded pilot.
