<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: Microsoft identity platform token claims (Entra ID)

Vendored verbatim by `scripts/vendor/entra-docs.sh`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/MicrosoftDocs/entra-docs>, published at
  <https://learn.microsoft.com/entra/identity-platform/>
- Pin: commit `448ee6e951776c77c5e6b8467687334ab5733398` (committed 2026-12-05T02:35:00Z)
- Fetched: 2026-12-20
- Licence: MIT, the repository's `LICENSE`, vendored beside this file
  ("Copyright (c) Microsoft Corporation."). The files are unmodified.
- Layout: the upstream paths, unchanged
- Files: 3
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `32722d9c1c621cd60924f57167eefae30110eac8897a04499d0db5aa06980d3f`

## What is here

The pages docs/ARCHITECTURE.md 4.4 and `src/models/issuer.rs` cite for the
claims of an Entra ID token, `xms_edov` among them:

- `LICENSE`
- `docs/identity-platform/id-token-claims-reference.md`
- `docs/identity-platform/optional-claims-reference.md`

## Refresh

1. Move the "Microsoft Entra documentation source" row of docs/VERSIONS.md
   to a newer commit of the default branch
   (`gh api "repos/MicrosoftDocs/entra-docs/commits?path=docs/identity-platform/optional-claims-reference.md&per_page=1"`).
2. Run `scripts/vendor/entra-docs.sh`, read the diff against the
   citations, and run `scripts/checks/versions.sh`.
