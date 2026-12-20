<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: ClamAV documentation (clamd, its protocol and freshclam)

Vendored verbatim by `scripts/vendor/clamav-docs.sh`. Never edit a file
here: change the pins in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/Cisco-Talos/clamav> and <https://github.com/Cisco-Talos/clamav-documentation>,
  published at <https://docs.clamav.net/>
- Pin of the source: tag `clamav-1.5.5`, commit `fef3d620025bbf4342535157fe553bd37c5fa801` (committed 2026-11-17T02:05:54Z),
  the release Ubuntu 26.04 ships
- Pin of the manual: commit `cf1523c08bfc85e9e5b1d06d3ad67bb649df1c89` (committed 2026-11-18T22:18:12Z)
- Fetched: 2026-12-20
- Licence: GNU General Public License version 2. The manual pages are part
  of ClamAV, whose `README.md` says "ClamAV is licensed for public/open
  source use under the GNU General Public License, Version 2 (GPLv2)", with
  `COPYING.txt` vendored beside them; the manual's `README.md`, vendored
  beside its page, says "This document is distributed under the terms of the
  GNU General Public License v2" and names version 2 "or (at your option)
  any later version". The files are unmodified.
- Layout: `clamav/` and `clamav-documentation/`, each with the upstream paths
- Files: 7
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `e6cf6586167ea2958882c46a0532f50ab1fe39efc9862b5410e2339a4b5a3041`

## What is here

The pages `docs/ARCHITECTURE.md` 4.10, `src/scan.rs` and
`deploy/hetzner/` cite:

- `clamav/COPYING.txt`
- `clamav/docs/man/clamd.8.in`
- `clamav/docs/man/clamd.conf.5.in`
- `clamav/docs/man/clamdscan.1.in`
- `clamav/docs/man/freshclam.conf.5.in`
- `clamav-documentation/README.md`
- `clamav-documentation/src/manual/Usage/ClamdProtocol.md`

## Refresh

1. When Ubuntu ships a new ClamAV release, move the "ClamAV source" row of
   docs/VERSIONS.md to its tag and commit
   (`gh api repos/Cisco-Talos/clamav/git/ref/tags/<tag>`), and the "ClamAV
   documentation source" row to the newest commit of the manual.
2. Run `scripts/vendor/clamav-docs.sh`, read the diff against the
   citations, and run `scripts/checks/versions.sh`.
