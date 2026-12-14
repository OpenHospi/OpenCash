<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Vendored inputs: fetched by a committed script, verbatim, with provenance

OpenCash vendors the sources it implements under `docs/specs/`: the Dutch
laws and the Belastingdienst and SBR material, the OWASP documents, the RFCs
and OpenID Connect documents, the NIST FIPS texts, the integration API
specifications and the Laravel for Rust docs of the pinned crate. Each tree
carries a `PROVENANCE.md`. `docs/VERSIONS.md` is the pin matrix.

## Rules

- **Every vendored file is fetched by a committed script** under
  `scripts/vendor/` (the shared helpers are in `scripts/vendor/lib/`) from
  the pin `docs/VERSIONS.md` records: a commit, an immutable publication, a
  dated version of a law, or a checksum. Never a moving tag or a `latest`
  URL, and never a copy made by hand.
- **Vendored files are verbatim.** `scripts/checks/versions.sh` hashes every
  vendored byte back against its row and its `PROVENANCE.md`, so a hand
  edit, a moved pin or a stale provenance fails. The
  `generated_file_guard.sh` hook refuses an Edit or Write under
  `docs/specs/` (only `docs/specs/README.md` is ours).
- **Every vendored tree carries a `PROVENANCE.md`:** the source, the pinned
  version, the date fetched, the licence as read, and how to refresh it.
  Vendored material keeps its upstream terms.
- **A source whose licence forbids redistribution, or states none,** is
  cache only: the script pins the URL and sha256, fetches it into the
  git-ignored `.vendor-cache/`, and commits only its `PROVENANCE.md`.
- **A source behind a login** (a partner API portal, a paid standard) is
  supplied by the owner: the script downloads nothing, finds the file the
  owner placed locally by its sha256, and commits it only when its terms
  allow reuse.
- **A new source** is a row in `docs/VERSIONS.md`, a fetch by its script and
  the citation that needs it, in one change.
- **Bumping a pin** is a deliberate change: rerun the script, read what
  changed against the citations in the code and `docs/ARCHITECTURE.md`, and
  record the new version in `PROVENANCE.md` and `docs/VERSIONS.md`.
- **Rules as code.** Fiscal rules (rates, exemptions, thresholds, filing
  periods, taxonomy elements) are generated from the vendored sources into
  Rust by a committed generator. Each generated rule carries its source
  citation and its validity period. Generated files open with an
  `@generated` marker and are never edited by hand; change the source data
  or the generator and regenerate.
- **No credential and no real financial or personal data** ever enters the
  tree under any name.
