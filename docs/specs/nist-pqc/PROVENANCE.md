<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: the NIST cryptography and digital identity standards

Vendored verbatim by `scripts/vendor/nist-pqc.sh` from NIST's publication
server, each the PDF the publication's DOI resolves to. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Fetched: 2026-12-16
- Files: 9
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `cda8be084f4957e87a4a14932bbef68ac1193aaeff16f747a3589e3efd57e50a`
- Editions: FIPS 203, FIPS 204 and FIPS 205 as published 2024-08-13 (the
  only editions on 2026-12-14; their CSRC pages list errata for a future
  update, which is not yet published); SP 800-227 as published in
  September 2025 (final); IR 8547 final (October 2026); FIPS 197 with its
  update 1 (May 2023); SP 800-38D (November 2007); SP 800-63B-4 and
  SP 800-63C-4 (July 2025)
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
| NIST IR 8547 | `NIST.IR.8547.pdf` | <https://nvlpubs.nist.gov/nistpubs/ir/2026/NIST.IR.8547.pdf> | `3049cdfdd7c20417cf588a3d55ace6e8813982d1499502b7ef69e9593b2dc280` |
| NIST FIPS 197 | `NIST.FIPS.197-upd1.pdf` | <https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.197-upd1.pdf> | `62c86eb567f13edb8f71826e985da870b04ef6381634f303cdb16e84d47becd1` |
| NIST SP 800-38D | `nistspecialpublication800-38d.pdf` | <https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf> | `d99f3921ccebca049e7522426553aba071dae14ec3d5b6041e8c111a6cb57bba` |
| NIST SP 800-63B-4 | `NIST.SP.800-63B-4.pdf` | <https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-63B-4.pdf> | `d9ab89576b5ae2cfb3ba37781110788dea27a85a5079496dbfc1a79834670afd` |
| NIST SP 800-63C-4 | `NIST.SP.800-63C-4.pdf` | <https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-63C-4.pdf> | `dce901711d044dcdd672fe28c2b012558786db0532e634bd65fa9506f88b3cdb` |

## Refresh

1. Read the CSRC page of each publication
   (<https://csrc.nist.gov/pubs/fips/203/final> and the like) for a revised
   edition, and <https://csrc.nist.gov/publications/fips> for a new one.
2. Move the "NIST ... document" row of docs/VERSIONS.md to its URL and
   sha256 (a new document is a new row and a new entry in the script).
3. Run `scripts/vendor/nist-pqc.sh` and `scripts/checks/versions.sh`.
