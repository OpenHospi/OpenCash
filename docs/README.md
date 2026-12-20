<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenCash documentation

The user manual lives on <https://docs.opencash.nl>, from `docs-site/`. This folder holds the
technical record.

| Where | What it holds |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | What is decided and built, by section number; code cites these numbers. The open questions are in its section 7. |
| [VERSIONS.md](VERSIONS.md) | Every version pin and vendored source; `scripts/checks/versions.sh` checks it. |
| [rules-as-code.md](rules-as-code.md) | How fiscal rules go from vendored sources to generated Rust. |
| [release.md](release.md) | The release checklist that `/release` walks. |
| [operations/](operations/) | Runbooks: PostgreSQL connections, OpenBao setup and restore, a security incident. The servers themselves are in [deploy/hetzner/README.md](../deploy/hetzner/README.md). |
| [research/](research/) | Dated evidence behind decisions, with sources. A research file records what was found; ARCHITECTURE.md records what was decided. |
| [legal/](legal/) | The legal texts (verwerkersovereenkomst, privacy statements, registers, procedures). |
| [specs/](specs/) | Vendored sources, fetched by `scripts/vendor/` and never edited by hand. |

A decision goes into ARCHITECTURE.md and its issue in the same change. A new research file gets a
date, its sources and a link from the ARCHITECTURE.md section it supports.
