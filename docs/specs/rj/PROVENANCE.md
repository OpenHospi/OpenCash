<!-- This file describes third-party material that is withheld; no copy of
     it is committed or cached, and it keeps its upstream terms. -->

# Provenance: Richtlijnen voor de Jaarverslaggeving (withheld)

Recorded by `scripts/vendor/rj.sh`. **No copy may be committed or cached**:
cite by chapter and paragraph only (for example "RJk C1.2" or "RJ 640.2").

- Source: the Raad voor de Jaarverslaggeving (<https://www.rjnet.nl/>). The
  Richtlijnen are published by Wolters Kluwer as the "Richtlijnen voor de
  Jaarverslaggeving voor middelgrote en grote rechtspersonen" (RJ-bundel)
  and "... voor micro- en kleine rechtspersonen" (RJk-bundel), in print and
  in the Inview platform, under a paid licence.
- Editions: editie 2026 applies to boekjaren beginning on or after
  2026-01-01; editie 2027 is available in Inview (secondary sources read
  on 2026-12-14). Each edition is a pin to record once the owner has it.
- Licence: copyright of the RJ and its publisher; no reuse is granted. Mode
  withheld until the owner licenses a copy and records its sha256 and
  edition in the row; then the script finds it in `$OPENCASH_RJ_DIR` (mode
  supplied) and still never commits it.
- How the owner obtains it: buy the RJk-bundel (and the RJ-bundel when a
  client crosses the small-entity limits) from Wolters Kluwer, or take an
  Inview subscription; a registeraccountant or AA usually has access.
- Machine-readable side: the NT21 taxonomy (cache only, see
  `docs/specs/sbr-nt/`) carries the RJ and KVK entry points for
  organisaties-zonder-winststreven, which give the line items without
  the guideline text.

## Rows

- RJ 640 Organisaties-zonder-winststreven: withheld
- RJk C1 Kleine organisaties-zonder-winststreven: withheld

## Refresh

1. When the owner has a licensed edition, record its sha256 and edition in
   the `RJ ...` row and set `OPENCASH_RJ_DIR` to the directory holding it.
2. Run `scripts/vendor/rj.sh` and `scripts/checks/versions.sh`.
