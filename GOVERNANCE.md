<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Governance

How decisions get made in OpenCash, who makes them, and how that changes.

## Current structure: one maintainer

OpenCash has a single maintainer ([MAINTAINERS.md](MAINTAINERS.md)) who holds
final say on every technical decision: what gets built, merged and released.
There is no steering committee and no vote. OpenHospi is the copyright holder
of its own work and the licensor of the project.

## Licensing

OpenCash is published under the MIT License. Contributors keep the
copyright in their work and sign off every commit under the
[Developer Certificate of Origin](DCO).

## Where decisions are recorded

| Kind of decision          | Where it lives                                          |
|---------------------------|---------------------------------------------------------|
| What to build, and why    | the issue, with its acceptance criteria                 |
| How a rule behaves        | the pull request, citing the legal or technical source  |
| The design                | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)          |
| Every pinned version      | [`docs/VERSIONS.md`](docs/VERSIONS.md)                  |
| A release's contents      | its `CHANGELOG.md` section and its milestone            |

## Becoming a maintainer

Sustained, reviewed contributions over several releases, a demonstrated grasp
of Dutch bookkeeping rules and of the codebase, and the maintainer's
invitation. A new maintainer gains a row in [MAINTAINERS.md](MAINTAINERS.md)
and their handle in [`.github/CODEOWNERS`](.github/CODEOWNERS).

## Changing this document

By pull request, merged by the maintainer.
