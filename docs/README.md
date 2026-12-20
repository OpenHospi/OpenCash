<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenCash documentation

The technical record of OpenCash: what is decided, how it runs and why. The user manual is
the Handleiding on <https://docs.opencash.nl>, built from `docs-site/`.

| Where | What it holds |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | What is decided and built, by section number; code cites these numbers. The open questions are in its section 7. |
| [VERSIONS.md](VERSIONS.md) | Every version pin and vendored source; `scripts/checks/versions.sh` checks it. |
| [rules-as-code.md](rules-as-code.md) | How fiscal rules go from vendored sources to generated Rust. |
| [release.md](release.md) | The release checklist that `/release` walks. |
| [operations/](operations/) | Runbooks: [PostgreSQL](operations/database.md) connections, [OpenBao](operations/openbao.md) setup and restore, the [Sentry](operations/sentry.md) settings, a [security incident](operations/incident.md). The servers themselves are in [deploy/hetzner/README.md](../deploy/hetzner/README.md). |
| [research/](research/) | Dated evidence behind decisions, with sources. A research file records what was found; ARCHITECTURE.md records what was decided. |
| [legal/](legal/) | The legal texts, version 1.0 adopted 2026-12-19 (the geheimhoudingsverklaring is still a concept), and the registers and procedures. |
| [specs/](specs/) | Vendored sources, fetched by `scripts/vendor/` and never edited by hand. |

A decision goes into ARCHITECTURE.md and its issue in the same change. A new research file gets a
date, its sources and a link from the ARCHITECTURE.md section it supports.
