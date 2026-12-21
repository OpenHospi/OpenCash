<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: OpenBao documentation (audit, policies, seals and post-quantum)

Vendored verbatim by `scripts/vendor/openbao-docs.sh`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/openbao/openbao>, published at <https://openbao.org/docs/>
- Pin: tag `v2.7.3`, commit `0439ef5812538733afb277b4445a54706edc1db7` (committed 2026-11-19T19:06:41Z), the release
  OpenCash runs
- Fetched: 2026-12-21
- Licence: Mozilla Public License 2.0, the repository's `LICENSE`,
  vendored beside this file ("Copyright (c) 2015 HashiCorp, Inc.",
  "Mozilla Public License, version 2.0"). The files are unmodified.
- Layout: the upstream paths, unchanged
- Files: 12
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `144116bf77cb0a9af2ff221b9cf5e1b5eed12e48371cc26c408713f6af0f2e78`

## What is here

The pages `docs/ARCHITECTURE.md` 4.1, `docs/operations/openbao.md` and
`docs/research/tenant-data-protection.md` cite:

- `LICENSE`
- `website/content/docs/api/secret/transit.mdx`
- `website/content/docs/audit/index.mdx`
- `website/content/docs/audit/file.mdx`
- `website/content/docs/commands/operator/generate-root.mdx`
- `website/content/docs/commands/token/create.mdx`
- `website/content/docs/concepts/policies.mdx`
- `website/content/docs/concepts/seal.mdx`
- `website/content/docs/configuration/seal/index.mdx`
- `website/content/docs/configuration/seal/static.mdx`
- `website/content/docs/configuration/seal/pkcs11.mdx`
- `website/content/community/rfcs/pqc.mdx`

## Refresh

1. When the OpenBao row of docs/VERSIONS.md moves to a new release, move
   the "OpenBao documentation source" row to that tag and its commit
   (`gh api repos/openbao/openbao/git/ref/tags/<tag>`).
2. Run `scripts/vendor/openbao-docs.sh`, read the diff against the
   citations, and run `scripts/checks/versions.sh`.
