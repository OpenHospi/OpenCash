<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: the NIST post-quantum cryptography standards

Vendored verbatim by `scripts/vendor/nist-pqc.sh` from NIST's publication
server, each the PDF the publication's DOI resolves to. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Fetched: 2026-12-14
- Files: 4
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `51a9a3a4319f3549ecbad300375c6df047946d435ec46fb87c6205bf923ef53b`
- Editions: FIPS 203, FIPS 204 and FIPS 205 as published 2024-08-13 (the
  only editions on 2026-12-14; their CSRC pages list errata for a future
  update, which is not yet published); SP 800-227 as published in
  September 2025 (final)
- Licence: works of NIST employees, not subject to copyright in the United
  States (17 U.S.C. 105). SP 800-227 states it itself: "This publication may
  be used by nongovernmental organizations on a voluntary basis and is not
  subject to copyright in the United States. Attribution would, however, be
  appreciated by NIST." NIST's "Copyright, Fair Use, and Licensing
  Statements for SRD, Data, Software, and Technical Series Publications"
  (<https://www.nist.gov/open/copyright-fair-use-and-licensing-statements-srd-data-software-and-technical-series-publications>),
  read on 2026-12-14, says for the Technical Series: "Works authored by NIST
  employees are not subject to Copyright protection within the United
  States; foreign rights are reserved. To the extent NIST may assert rights
  outside of the United States, the public is granted the non-exclusive,
  perpetual, paid-up, royalty-free, worldwide right to reprint works in all
  formats including print, electronically, and online, and in all
  subsequent editions, and derivative works." Each file is the whole
  publication, unmodified; the attribution is this file: the material is
  NIST's, republished courtesy of the National Institute of Standards and
  Technology.

| Document | File | Source | sha256 |
|---|---|---|---|
| NIST FIPS 203 | `NIST.FIPS.203.pdf` | <https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.203.pdf> | `fe1f12f32a7e44ec9fdebbf400cda843a40b506dee676725234dc6f7923b6cac` |
| NIST FIPS 204 | `NIST.FIPS.204.pdf` | <https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf> | `57239b9f84c03227eda3ca0991204dc7764c79af9ce2e6824eda774918d46b6b` |
| NIST FIPS 205 | `NIST.FIPS.205.pdf` | <https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.205.pdf> | `8ef34228276f3386d23cb0da8c14592b8cfb0db3358016bba64df7a004f8d13d` |
| NIST SP 800-227 | `NIST.SP.800-227.pdf` | <https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-227.pdf> | `41e427a461c1ae0ceed2a68dc29507400983d1d495c35631306d0f4803ca4614` |

## Refresh

1. Read the CSRC page of each publication
   (<https://csrc.nist.gov/pubs/fips/203/final> and the like) for a revised
   edition, and <https://csrc.nist.gov/publications/fips> for a new one.
2. Move the "NIST ... document" row of docs/VERSIONS.md to its URL and
   sha256 (a new document is a new row and a new entry in the script).
3. Run `scripts/vendor/nist-pqc.sh` and `scripts/checks/versions.sh`.
