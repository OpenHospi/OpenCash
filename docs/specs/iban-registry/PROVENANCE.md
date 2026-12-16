<!-- This file describes third-party material that the owner supplies; no
     copy of it is committed, and it keeps its upstream terms. -->

# Provenance: SWIFT IBAN Registry (supplied by the owner, cache only)

Recorded by `scripts/vendor/iban-registry.sh`. **No copy may be committed.**

- Source: SWIFT, the registration authority of ISO 13616, publishes the
  IBAN Registry (a PDF and a tab-separated TXT, one release a few times a
  year) at
  <https://www.swift.com/standards/data-standards/iban-international-bank-account-number>.
  The site answered automated clients with "SWIFT site off-line" (HTTP
  403) on 2026-12-17, so the owner downloads a release in a browser.
- What it is read for: the length and format of an IBAN per country, next
  to the mod-97 check of ISO 13616 (ISO 13616 itself is paid and cited by
  section only)
- Licence: not read yet, because no copy could be fetched. Until the
  owner reads the terms of a supplied release, it is cache only.

## Rows

- SWIFT IBAN Registry: withheld

## Refresh

1. Download the newest release (PDF and TXT) from the page above, put the
   sha256 of the TXT in the `SWIFT IBAN Registry` row with its release
   number and date.
2. Run `OPENCASH_IBAN_REGISTRY_DIR=<folder> scripts/vendor/iban-registry.sh`
   and `scripts/checks/versions.sh`.
