<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Hosting OpenCash: Hetzner, UpCloud and an EU market scan

**Decision (owner, 2026-12-16): stay on Hetzner and run PostgreSQL 18 on our own server.** A managed PostgreSQL cannot be set to X25519MLKEM768 on the database connection, and Hetzner gives two countries for the backups.

This file is the evidence behind that decision: what OpenCash needs, the
Hetzner facts, why a managed database was rejected, where backups can go,
and one row per other provider scanned. `docs/ARCHITECTURE.md` records the
result: the servers in section 2 (Stack, "Hosting"), OpenBao in 4.1, the
backups in 4.11 and the sub-processors in 4.13.

Researched 2026-12-16 from the providers' own pages, with a neutral client
(`opencash-check`) and a headless browser where a page needed one. Prices
are euros per month excluding VAT, unless a line says otherwise.
"Unverified" means the official pages did not settle it.

The server sizes chosen afterwards (a CAX21 app server with PostgreSQL and
a CAX11 OpenBao server, both in Falkenstein; owner, 2026-12-17 and
2026-12-19, #367) are in `docs/ARCHITECTURE.md` section 2. The prices in
section 7 below are those of the scan, when the CAX plans were marked "not
available".

## 0. What OpenCash needs (from the repository)

- `.claude/memory/hosting-hetzner-eu.md`: Hetzner (EU) is the decided host;
  no service outside the EU receives tenant data.
- `.claude/memory/backups-two-hetzner-locations.md`: encrypted backups, a
  short-lived copy on the server's disk in Falkenstein and the only off-host
  copy in Nuremberg Object Storage (owner, 2026-12-17); backups age out
  within 35 days; a monthly restore test.
- `.claude/memory/openbao-single-server.md`: one OpenBao instance with its
  static unseal key on its own server, on the private network.
- `.claude/memory/post-quantum-required.md`: TLS 1.3 with X25519MLKEM768.
  `docs/ARCHITECTURE.md` 4.2: terminate TLS ourselves, never on a load
  balancer without post-quantum key exchange.
- `.claude/memory/no-unencrypted-db-traffic.md`: `sslmode=verify-full` with
  a root certificate on every database connection.
- Row-level security: the app owns its tables with `FORCE ROW LEVEL
  SECURITY`, and a connection as superuser or with `BYPASSRLS` is refused
  (`src/config/database.rs`). `database/roles.sql` creates `opencash` and
  `opencash_admin` as `LOGIN NOSUPERUSER NOBYPASSRLS` and says "Run once per
  PostgreSQL server by a superuser". The migrations use no superuser-only
  feature (no `CREATE EXTENSION`, event trigger or `ALTER SYSTEM`; checked
  with grep over `database/` and `src/`).
- The sub-processor list (`docs/ARCHITECTURE.md` 4.13) names Hetzner Online
  GmbH with Hetzner Finland Oy. Moving or adding a host changes that list
  and the verwerkersovereenkomst, with 14 days' notice to the verenigingen.

## 1. Hetzner

### 1.1 Company, certification, jurisdiction

- Hetzner Online GmbH, Industriestr. 25, 91710 Gunzenhausen, Germany, HRB
  6089 Ansbach (https://www.hetzner.com/legal/legal-notice/).
- ISO/IEC 27001:2022 for Hetzner Online GmbH and Hetzner Finland Oy, scope
  "the infrastructure, operation and customer support of the data center
  parks in all three locations: Nuremberg, Falkenstein, and Helsinki"
  (https://www.hetzner.com/unternehmen/zertifizierung/). Hetzner owns its
  data centres.
- Cloud locations in Germany, Finland, Singapore and the USA
  (https://www.hetzner.com/cloud/). Hetzner sells servers in Ashburn and
  Hillsboro (https://www.hetzner.com/cloud/regular-performance/). Whether
  a US court can compel a US subsidiary to produce data its EU parent holds
  is a legal question no lawyer has looked at; UpCloud, OVHcloud, IONOS and
  Leaseweb have the same shape.
- Hetzner accepts orders only from German and Finnish authorities
  (https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner).
- The DPA is in our records (`docs/ARCHITECTURE.md` 4.13: Hetzner
  verwerkersovereenkomst v1.1, 14 days' notice of new sub-processors).

### 1.2 Products and prices at the time of the scan

Hetzner's prices differ by location: Helsinki (HEL1) is cheaper than
Nuremberg (NBG1) and Falkenstein (FSN1). The pages say "Price incl. IPv4".

Regular Performance (shared AMD vCPU, 20 TB traffic in the EU;
https://www.hetzner.com/cloud/regular-performance/):

| Plan | vCPU | RAM | Disk | HEL1 | NBG1 / FSN1 |
|---|---|---|---|---|---|
| CPX02 | 1 | 1 GB | 20 GB | €5.49 | €6.49 |
| CPX12 | 1 | 2 GB | 40 GB | €9.99 | €11.99 |
| CPX22 | 2 | 4 GB | 80 GB | €16.99 | €19.99 (NBG1 only) |
| CPX32 | 4 | 8 GB | 160 GB | €30.49 | €35.99 |
| CPX42 | 8 | 16 GB | 320 GB | €59.49 | €69.99 |

- Cost-Optimized: CX23 2 vCPU/4 GB/40 GB €5.99, CX33 4/8 GB €8.99, CAX11
  (Arm) 2/4 GB €6.49, in NBG1 and HEL1, marked "not available" on
  2026-12-16 (https://www.hetzner.com/cloud/cost-optimized/).
- General Purpose (dedicated AMD vCPU): CCX13 2/8 GB/80 GB €36.99 HEL1,
  €43.49 NBG1 (https://www.hetzner.com/cloud/general-purpose/).
- The static HTML of every plan page carries "This product is currently
  unavailable"; whether that is a template default or real stock is
  unverified.
- Server Backups "starting at €1.0980" (20% of the plan; 7 daily slots, on
  the same server) and snapshots €0.0143/GB
  (https://www.hetzner.com/cloud/regular-performance/). OpenCash keeps both
  off (`docs/ARCHITECTURE.md` 4.11).
- Object Storage: €6.49/month including 1 TB storage and 1 TB egress, then
  €0.0087 per TB-hour and €1 per TB egress; in FSN1, NBG1 and HEL1, with
  object locking and versioning
  (https://www.hetzner.com/storage/object-storage/).
- Private networks: "The Networks feature is free. The traffic on the
  private network interfaces is free"
  (https://docs.hetzner.com/cloud/networks/faq/).
- Cloud Firewall: free, stateful, attachable to many servers
  (https://docs.hetzner.com/cloud/firewalls/faq/).
- Load Balancer: LB11 €7.49, LB21 €21.49, LB31 €42.99
  (https://www.hetzner.com/cloud/load-balancer/). "If you configure the
  service ... with HTTPS, the encrypted connection will terminate at the
  Load Balancer"; TCP services pass the traffic through, with Proxy
  Protocol for the client IP
  (https://docs.hetzner.com/cloud/load-balancers/faq/). Which key exchange
  the HTTPS mode offers is not documented. TCP passthrough keeps
  X25519MLKEM768 end to end.
- Managed PostgreSQL: none. PostgreSQL 18 runs on a server we run, so the
  roles, `ssl_groups` and the CA are ours.
- No managed KMS or HSM product (`docs/research/tenant-data-protection.md`
  5.1).

### 1.3 Reliability on 2026-12-16

The status page showed an open "vSwitch coupling fault" since 2026-11-25,
with the workaround to detach and reattach servers from the private
network, and "Object Storage HEL: bucket creation temporarily unavailable"
since 2026-11-18 (https://status.hetzner.com/). The vSwitch fault concerns
dedicated-server vSwitches coupled with cloud networks; whether it affects
a cloud-only network is unverified.

## 2. Why a managed PostgreSQL was rejected

Two facts hold for every managed PostgreSQL in the scan.

1. **The database TLS key exchange is classical unless the operator changes
   it.** PostgreSQL 18's `ssl_groups` defaults to `X25519:prime256v1`
   (https://www.postgresql.org/docs/18/runtime-config-connection.html). No
   managed provider documents a change, and none documents X25519MLKEM768
   on its database endpoint. Our client offers X25519MLKEM768
   (`docs/ARCHITECTURE.md` 4.2), so on a managed database the app to
   database hop negotiates classical X25519. On a self-run PostgreSQL 18
   built against OpenSSL 3.5 or newer we set `ssl_groups` ourselves.
   `post-quantum-required.md` says "never claim post-quantum safety for a
   path no test shows"; a managed database makes that path classical. This
   is the deciding fact.
2. **The roles work everywhere that documents them.** UpCloud `upadmin`,
   OVHcloud `avnadmin`, Exoscale and IONOS give a non-superuser admin that
   can `CREATE ROLE`, so `opencash LOGIN NOSUPERUSER NOBYPASSRLS` is
   possible. `CREATE ROLE` only needs `CREATEROLE`, and a role without
   `BYPASSRLS` is the PostgreSQL default. Whoever holds the admin password
   can act as the app role, the same trust as root on a self-run server.
   Whether `avnadmin` holds `BYPASSRLS` itself differs by source (Exoscale:
   yes; OVHcloud: not listed); it does not matter while the app never
   connects as that account.

Running PostgreSQL ourselves also settles `verify-full`: we own the CA and
the server certificate. On a managed service the hostname on the server
certificate and the CA download had to be checked per provider, and several
leave it undocumented (table in section 5).

No provider documents X25519MLKEM768 on a TLS-terminating load balancer.
Every provider that sells one offers TCP passthrough, which keeps our
rustls handshake. With one app server, no load balancer is needed.

## 3. Backup locations

- **Hetzner:** Object Storage in FSN1, NBG1 (Germany) and HEL1 (Finland),
  one account (https://www.hetzner.com/storage/object-storage/). Server
  Backups stay on the same server. HEL1 bucket creation was unavailable on
  2026-12-16 (section 1.3); the bucket went to NBG1
  (`backups-two-hetzner-locations.md`).
- **UpCloud:** "All backups are stored in the same data centre as the
  origin Cloud Server"
  (https://upcloud.com/docs/products/block-storage/backups/), so server
  backups give no second location. Object Storage runs in FI-HEL2,
  DE-FRA1, SE-STO1 and DK-CPH1, each reachable from every EU zone
  (https://upcloud.com/docs/products/managed-object-storage/availability/).
  Managed PostgreSQL in Amsterdam keeps its own backups in Frankfurt
  (https://upcloud.com/docs/products/managed-postgresql/backups/).
- **Others:** the "Two EU locations, one account" column of section 5.
  Netherlands-only (TransIP), Switzerland-only (Infomaniak), Stockholm-only
  compute (Elastx), one location (Greenhost, one.com) or no S3 (netcup)
  need a second provider for an off-site copy, which adds a sub-processor,
  a second DPA and 14 days' notice to every vereniging.

## 4. UpCloud, the runner-up

UpCloud is the best managed option found, and the memory
`hosting-hetzner-eu.md` names it the runner-up if a managed database is ever
wanted. Its facts, from its own pages:

| Claim | Source |
|---|---|
| UpCloud Oy, Finnish company, Business ID 2431560-5, Helsinki; governing law Finland | https://upcloud.com/terms-of-service/ (1.1, 31.1) |
| Wholly owned subsidiaries outside the EU, among them UpCloud USA Inc.; EU data centres "are operated directly by UpCloud Oy, and no subprocessors will be utilised" | https://upcloud.com/terms-of-service/ (DPA Appendix 1) |
| ISO/IEC 27001:2022 certificate by Kiwa; "Data centers are not in the scope" (co-location at Digital Realty, Equinix, Telia) | https://upcloud.com/media/upcloud_iso27001_2026.pdf, https://upcloud.com/data-centers/ |
| DPA in the Terms of Service: 30 days' notice of a new sub-processor, breach notice "without undue delay", liability capped at twice six months' fees | https://upcloud.com/terms-of-service/ (DPA 9.3, 11; 19.2) |
| EU/EEA locations: Helsinki, Stockholm, Piteå, Stavanger, Copenhagen, Amsterdam, Frankfurt, Warsaw, Madrid | https://upcloud.com/data-centers/ |
| Managed PostgreSQL 15 to 18; the API example shows PG 18 as `"preview"`, so GA is unverified | https://upcloud.com/docs/products/managed-postgresql/supported-extensions/, https://developers.upcloud.com/1.3/16-managed-database/ |
| `upadmin` "can create users and databases ... It isn't a superuser"; it "has the access of every user created ... by upadmin itself" | https://upcloud.com/docs/products/managed-postgresql/users-and-permissions/ |
| A private CA per account for Managed Databases (`GET /1.3/database/certificate`); documented strings use `sslmode=require`; hostname on the certificate and TLS groups unverified | https://developers.upcloud.com/1.3/16-managed-database/ |
| Daily full backup, WAL every 5 minutes, PITR; restore to another location through the API | https://upcloud.com/docs/products/managed-postgresql/backups/ |
| Prices: Starter 2 vCPU/4 GB €12; Managed PostgreSQL Developer 2 GB €14, Standard 8 GB €60; Object Storage €5 per 250 GB; SDN, router and firewall €0 | https://upcloud.com/pricing/ |
| Managed Load Balancer has a TCP (layer 4) mode; TLS groups of the HTTP mode undocumented | https://developers.upcloud.com/1.3/17-managed-loadbalancer/ |
| "24/7 in-house user support"; SLA credits capped at 30 days' fees per incident | https://upcloud.com/about/, https://upcloud.com/terms-of-service/ (SLA) |

Choosing UpCloud gives up post-quantum TLS on the database hop and needs a
trial that proves `verify-full` against `*.db.upclouddatabases.com` and
runs `database/roles.sql` as `upadmin`. A move also changes the hosting
and backup memories, `docs/ARCHITECTURE.md` (section 2, 4.1, 4.13) and the
verwerkersovereenkomst; that is an owner decision.

## 5. EU market scan

One row per provider. "Starting setup" is an app server, a database (self-run
unless the row says managed) and a small OpenBao server, priced from the
source on 2026-12-16.

| Provider | Owner, jurisdiction | Two EU locations, one account | Private net, firewall, S3, API | Managed PostgreSQL 18 that fits | Starting setup | Support, track record | Source |
|---|---|---|---|---|---|---|---|
| Hetzner | Hetzner Online GmbH, DE; owns its data centres | yes: NBG1, FSN1 (DE) and HEL1 (FI) | yes; free net and firewall; S3 €6.49/TB | none; self-run PG 18 | ~€49 (HEL1) | ISO 27001 covers its DCs; open vSwitch fault since 2026-11-25 | section 1 |
| UpCloud | UpCloud Oy, FI; co-location DCs; US subsidiary | yes | yes, all free; S3 €5/250 GB; Terraform | PG 15 to 18; `upadmin` not superuser; `verify-full` hostname and TLS groups unverified | €34 managed DB, €32 self-run | 24/7 in-house; 99.99% to 99.999% SLA with credits | section 4 |
| OVHcloud | OVH Groupe SA, FR; a Canadian court upheld an RCMP production order for EU-stored data (2025) | yes: GRA, SBG, RBX, PAR, FRA, WAW, MIL | yes; vRack free; S3 ~€1.77/250 GB | PG 18, `avnadmin` not superuser, `verify-full` documented, backups in two regions; 2-day PITR on the cheapest plan | ~€30 self-run, ~€73 managed | 24/7; Strasbourg fire 2021 | https://docs.ovhcloud.com/en/guides/public-cloud/databases/postgresql-secure-connection-tls, https://docs.ovhcloud.com/en/guides/public-cloud/databases/postgresql-users-roles-grants, https://www.ovhcloud.com/en-ie/public-cloud/prices/, https://www.theregister.com/2025/11/27/canada_court_ovh |
| IONOS | IONOS Group SE, DE (United Internet 63.8%, Warburg Pincus 21.2%); US subsidiary | yes | yes; S3 in Berlin | PG 18; initial user without SUPERUSER or BYPASSRLS; CA, `verify-full` and price unverified | ~€25.50 self-run | BSI C5 | https://docs.ionos.com/cloud/databases/postgresql/overview/limitations.md, https://www.ionos.de/server/vps, https://www.ionos-group.com/investor-relations/share/details-on-the-share.html |
| Cyso Cloud | Cyso B.V., Alkmaar NL, Dutch-owned | yes: AMS and FRA | yes (OpenStack); S3 €0.055/GB with Object Lock; TCP LB €10.95 | closed beta, no version, role model or price | ~€68 self-run | office hours plus a 24/7 emergency line; network incidents 2025 to 2026 | https://cyso.com/services/cloud-databases, https://cyso.com/pricing, https://status.fuga.cloud/history.rss |
| Exoscale | Akenes SA, CH; A1 Telekom Austria (América Móvil) | yes: FRA, MUC, VIE, MAD, SOF, ZAG | yes; free VPC; S3 ~€0.02/GB; Terraform | PG 18 default, app role without BYPASSRLS, `verify-full` documented; public endpoint with IP filter, no private network; PITR from €99.86 | ~€100 self-run, ~€156 managed | paid support from €50; free support best effort | https://community.exoscale.com/product/dbaas/service-specific/postgresql/overview/security/index.md, https://www.exoscale.com/pricing/ |
| Scaleway | iliad group, FR | yes: PAR, AMS, WAW | yes | stops at PG 17 | ~€46 self-run | fr-par incidents 2024 to 2026 | https://raw.githubusercontent.com/scaleway/docs-content/main/pages/managed-databases-for-postgresql-and-mysql/reference-content/pg-version-updates.mdx, https://www.scaleway.com/en/pricing/virtual-instances/ |
| TransIP | team.blue, BE (Hg, CPP Investments) | Netherlands only (Amsterdam, Alblasserdam) | yes; S3 €0.01/GB; community Terraform only | none | ~€50 (€65 to €75 with offsite backup) | weekdays 08:00 to 24:00, not 24/7 | https://www.transip.nl/vps/, https://www.transip.nl/object-store/, https://www.transip.nl/transip/contact/ |
| STACKIT | Schwarz Digits, DE | yes: EU01 (DE), EU02 (AT) | yes | PG 18 in beta; `verify-full` undocumented | ~€101 self-run, ~€148 managed | BSI C5 Type 2; eu01 disruption July 2026 | https://docs.stackit.cloud/products/databases/postgresql-flex/reference/lifecycle/, https://stackit.com/en/prices/cloud, https://status.stackit.cloud/ |
| netcup | netcup GmbH, DE | DE and AT, no S3 | partial; no S3, no managed LB | none | ~€29 self-run, second provider for backups | budget | https://www.netcup.com/en/server/vps, https://www.netcup.com/en/storage-and-backup-solutions/storage-space |
| Leaseweb | OCOM group, NL; Leaseweb USA, Inc. in the group | AMS and FRA, as separate sales entities | yes; private network for VPS unverified | none | ~€23 (VPS) to ~€99 (Public Cloud) | 24/7; ISO 27001, SOC 1/2; cyberattack Aug 2023 | https://www.leaseweb.com/en/about-us/sovereignty, https://www.leaseweb.com/en/products-services/cloud/virtual-private-server, https://www.techzine.eu/news/security/110586/cyber-attack-hits-international-hosting-service-of-leaseweb/ |
| Infomaniak | Geneva, founder- and foundation-owned | Switzerland only (adequacy decision) | yes (OpenStack) | none (MySQL only) | ~€30 to €36 | weekday phone | https://www.infomaniak.com/en/hosting/public-cloud/prices, https://www.infomaniak.com/en/hosting/public-cloud/database |
| Elastx | Elastx AB, Stockholm, SE | compute in Stockholm only; second site only through a technical preview | yes | PG 14 to 17 | ~€152 self-run | 24/7 included; two-day OpenStack disturbance June 2026 (third-party report) | https://elastx.se/en/postgresql, https://elastx.se/en/openstack, https://pingoru.io/providers/elastx/outage-history |
| T Cloud Public (Open Telekom Cloud) | T-Systems, DE; Deutsche Telekom holds 52.8% of T-Mobile US | yes: eu-de, eu-nl | yes | PG 13 to 18 in the guide; `root` role rights and `verify-full` undocumented | ~€177 to €195 | 24/7; BSI C5, TISAX | https://www.open-telekom-cloud.com/en/products-services/core-services/relational-database-service, https://calculator.otc-service.com/en/open-telekom-price-api/ |
| one.com | one.com Group AB, SE; Cinven with Ontario Teachers' | no; servers in Denmark | firewall inbound only; private net only by arrangement; no S3; API v0.0.1, no Terraform | none | ~€15 for three S servers, plus backups and a second provider | 99.99% with no stated remedy; DPA URL redirects | https://www.one.com/nl-nl/vps/, https://vps.one.com/docs/api, https://www.one.com/nl-nl/legal/algemene-voorwaarden/ |
| Contabo | Contabo GmbH, DE; majority owner KKR (US) | one EU S3 region | partial | none | ~€25.50 | Nuremberg outage Sept 2024 | https://contabo.com/en/vps/, https://www.kkr.com/content/dam/kkr/country-sites/de/press-release/20220608-pressemitteilung-kkr-erwirbt-mehrheitsbeteiligung-am-globalen-cloud-infrastruktur-und-hosting-anbieter-contabo.pdf, https://heise.de/-9855587 |
| Greenhost | Greenhost BV, part of The Sharing Group, NL | one location | no documented private net, no S3, no DPA found | none | ~€71 | office hours; data breach April 2026 (IBANs and e-mail of 59 customers) | https://greenhost.net/products/vps/, https://greenhost.net/blog/2026/05/22/customer-data-breach/ |
| Gcore | G-Core Labs S.A., LU; ownership not published; the MSA allows transfers outside the EEA (8.4) | EU S3 only in Luxembourg-2 | yes | PG 13 to 15, beta | ~€48 plus volumes | outages 2024 and 2026 | https://gcore.com/legal, https://docs.gcore.com/cloud/managed-database-postgresql.md, https://status.gcore.com/ |

Switzerland is outside the EU and EEA, but the European Commission lists it
under its adequacy decisions
(https://commission.europa.eu/law/law-topic/data-protection/international-dimension-data-protection/adequacy-decisions_en),
so a transfer rests on GDPR art. 45. It is still a transfer outside the EU,
which matters for an "EU only" sub-processor promise.

## 6. Ranking

1. **Hetzner (stay).** Own data centres in Germany and Finland under one
   ISO 27001 scope, already in the verwerkersovereenkomst, free private
   network and firewall, 20 TB traffic, S3 in both countries. Self-run
   PostgreSQL 18 keeps the roles, the CA and post-quantum TLS to the
   database under our control. The cost is the operations work (patching,
   backups, restore tests).
2. **UpCloud (best managed option).** Section 4. Open: `verify-full`
   hostname, classical TLS to the database, Starter plans on
   previous-generation CPUs, co-location data centres outside its ISO scope.
3. **OVHcloud.** Cheapest credible managed PostgreSQL 18 with documented
   `verify-full` and two-region backups. The Canadian production order
   shows that a non-EU subsidiary can expose EU data.
4. **IONOS.** German with PostgreSQL 18 and C5, but `verify-full` and the
   database price are undocumented.
5. **Cyso Cloud.** Dutch-owned with Amsterdam and Frankfurt in one account;
   its database is a closed beta and support is office hours.
6. **Exoscale.** The best-documented managed PostgreSQL, but no private
   network to the database, a Swiss contract and ~€100 to €156.
7. **Scaleway.** Fine with self-run PostgreSQL; managed stops at 17.

Not recommended: TransIP (Netherlands only), STACKIT and T Cloud Public
(cost), netcup and Infomaniak (no second EU location with S3 at one
provider), Elastx (Stockholm only, no PG 18), Leaseweb (split entities, US
sister), one.com (no second location, private network only by
arrangement, no SLA remedy, DPA unreadable), Contabo (US owner, Nuremberg
outage), Greenhost (2026 breach, no DPA found), Gcore (opaque ownership,
transfers outside the EEA).

Do not mix providers: Hetzner covers two countries for the backups, and a
second provider adds a sub-processor, a second DPA and 14 days' notice to
every vereniging.

## 7. Cost at the time of the scan

Prices exclude Dutch VAT (21%).

| Part | Hetzner (recommended) | UpCloud (managed database) |
|---|---|---|
| App | CPX22 HEL1, €16.99 | Starter 2 vCPU/4 GB NL-AMS1, €12 |
| Database | CPX22 HEL1, self-run PG 18, €16.99, plus 20% server backups €3.40 | Managed PG 18 Developer 2 GB, 3-day PITR, backups in DE-FRA1, €14 |
| OpenBao | CPX02 HEL1, €5.49 | Starter 1 vCPU/1 GB, €3 |
| Off-site backups | Object Storage NBG1, €6.49 | Object Storage FI-HEL2 250 GB, €5 |
| Network, firewall | €0 | €0 |
| Total | ~€49.36 (~€25 if CX23 returns) | €34 |

At a few hundred verenigingen the scan estimated about €120 to €130 a month
at Hetzner (a larger app server, a dedicated-vCPU database and a streaming
replica in NBG1) and about €160 to €170 at UpCloud (Standard database with a
second HA node). A load balancer is only needed for a second app server,
in TCP passthrough.

## 8. What could not be verified

- Hetzner: the stock of each plan; the volume price; the key exchange of
  the load balancer in HTTPS mode; the scope of the open vSwitch fault.
- UpCloud: whether PG 18 is GA; whether the server certificate allows
  `verify-full`; the TLS groups of the managed PostgreSQL and the load
  balancer; whether `upadmin` holds `BYPASSRLS`; shared or dedicated vCPU on
  Starter and Premium.
- one.com: the DPA text, the backup add-on price, the private network
  price, any SLA remedy, the prices after the first month.
- Every provider: the TLS key-exchange groups of its TLS-terminating load
  balancer and its managed PostgreSQL endpoint (none documents
  X25519MLKEM768).
- CLOUD Act exposure through EU-parented companies with US subsidiaries
  (Hetzner, UpCloud, OVHcloud, IONOS, Leaseweb) is a legal question; no
  lawyer has looked at it.
