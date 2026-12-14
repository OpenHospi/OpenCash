---
name: no-personal-data-in-requests
description: No session or worker sends the owner's name, e-mail or other personal contact to an external service, User-Agent included; use a neutral agent string such as opencash-check
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every external call (a registry, a specification site, an API, an MCP
server) uses a neutral User-Agent such as `opencash-check` and carries no
personal contact, even when a service asks for one.

**Why:** a request header is stored in someone else's logs.

**How to apply:** every brief that may call an external API says so. Tenant
and member data never leaves OpenCash except to the integration it belongs
to. A slip is reported to the owner, never hidden.
