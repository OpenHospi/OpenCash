---
name: observability-sentry-eu
description: Errors and traces go to Sentry org stichting-openhospi in the EU region (de.sentry.io); never send ledger data, amounts tied to people, or personal data (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Observability uses Sentry, organisation `stichting-openhospi`, in the EU
region (`de.sentry.io`), fed through the OpenTelemetry exporter the
framework provides.

Sentry is listed as a sub-processor for safety, with its AI features off and
a short retention (owner, 2026-12-15; [[verwerkersovereenkomst-and-processors]]).

**Why:** owner decision, 2026-12-14; EU data residency, and telemetry is
outside the tenant encryption boundary.

**How to apply:** never send ledger data, an amount tied to a person, or
personal data (names, e-mail addresses, IBANs, request or response bodies,
tokens) to Sentry. Events carry ids and status codes; scrub before send and
test it (`.claude/rules/reliability.md`, Observability). The DSN comes from
the environment, never the tree.
