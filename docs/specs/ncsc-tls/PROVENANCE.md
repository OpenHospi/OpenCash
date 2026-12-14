<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: NCSC-NL TLS guidelines (cache only)

Fetched by `scripts/vendor/ncsc-tls.sh` into the git-ignored
`.vendor-cache/ncsc-tls/`. **No copy may be committed**: this file is the only part of
the corpus in the tree, and `scripts/checks/versions.sh` fails when a copy
reaches it.

- Source: <https://www.ncsc.nl/api/media/sites/default/files/TLS%20guidelines%202026-12%20NL%20v1.0.pdf>, linked from
  <https://www.ncsc.nl/documenten/publicaties/2021/januari/19/ict-beveiligingsrichtlijnen-voor-transport-layer-security-2.1>
  as "TLS guidelines 2026-12 NL v1.0" (published 2026-12-09; "gebaseerd op
  de beschikbare informatie tot en met 27 november 2026")
- Edition: "Transport Layer Security (TLS) Beveiligingsrichtlijnen 2026-12
  versie 1.0", the newest on 2026-12-14, superseding the 2025-05 edition
- Fetched: 2026-12-14
- sha256: `722ff4099edceac0045c3a45de0f226e9f0297f2a4abfbacd758d5107e0669cc`
- Cached as: `.vendor-cache/ncsc-tls/TLS_guidelines_2026-12_NL_v1.0.pdf`
- Licence: the document states none. <https://www.ncsc.nl/copyright>,
  read on 2026-12-14, says: "Tenzij anders vermeld is op de inhoud van deze
  website de Creative Commons zero-verklaring (CC0) van toepassing." and
  "De CC0 is niet op foto's en logo's van toepassing. Het is dus niet
  toegestaan om een foto of logo te hergebruiken, tenzij bij een foto of
  logo is aangegeven dat dit wel is toegestaan." The PDF carries the NCSC
  logo on its cover, which a verbatim copy cannot leave out, so whether a
  verbatim copy may be redistributed is not clear: cache only, by the rule
  of `.claude/rules/vendored-inputs.md`. Cite it by chapter and table.

## Refresh

1. Read the NCSC publication page above for a newer edition.
2. Move the "NCSC-NL TLS guidelines document" row of docs/VERSIONS.md to its URL and sha256, and read
   its terms again.
3. Run `scripts/vendor/ncsc-tls.sh` and `scripts/checks/versions.sh`.
