<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Congressus kennisbank articles (cache only)

- Source: the Congressus help centre, <https://support.congressus.nl/nl/>,
  the articles `docs/ARCHITECTURE.md` 4.4, 4.5 and question 11 cite as
  "kennisbank <number>": sign-in with OpenID Connect, the OAuth2 app, the
  scopes, `acr` and `amr`, two-step verification, API keys, SEPA mandates
  and payments
- Licence: none stated on the articles; Congressus's terms reserve all
  rights (`docs/specs/congressus-api/PROVENANCE.md`), so they are cache
  only. An article has no version, so its pin is the hash of its text
  on the fetch date.
- Fetched: 2026-12-16 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/congressus-kennisbank/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `f7e50744cb11b1a5356def93ba1958d7eac46ff634f73b626ea91a6cf61863b4`
  (the "Congressus kennisbank articles" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, whitespace collapsed), because the page carries
a fresh nonce on every fetch; the pin of a PDF or XML file is the sha256
of its bytes.

- `1163422.html` pin `32cf955869582cfe70c46ac18324af0127e70fa2599f8fed92b3f78b36496ab6` (99858 bytes as served)
  <https://support.congressus.nl/nl/articles/1163422-authenticatie-in-twee-stappen-instellen>
- `2579968.html` pin `7cf38a1b1f28fe353f143ef01093c216188bd4e234b8dff08c1631827412ab5f` (98075 bytes as served)
  <https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen>
- `2637210.html` pin `c64c7d93b4e0ee0e96741cb9f944811c7f58a01177c49cbf2b02606dcc42e8ca` (109376 bytes as served)
  <https://support.congressus.nl/nl/articles/2637210-welke-scopes-zijn-er-beschikbaar>
- `2743284.html` pin `ab1261cf66d5be55f9aa6fdc6f754ad42d5723f4e0da5824da5cb7baba5d32a2` (131440 bytes as served)
  <https://support.congressus.nl/nl/articles/2743284-hoe-verloopt-inloggen-met-congressus>
- `2781242.html` pin `1bd75a08c8c7858154189c6971aedf9f45b946cd38f0b33fedd93e541b011e10` (88687 bytes as served)
  <https://support.congressus.nl/nl/articles/2781242-toegang-tot-de-congressus-api>
- `4449174.html` pin `06577629736de1dba290c1a45a5bf7c89aa67060a70ad2dfb7d528e49883705f` (99983 bytes as served)
  <https://support.congressus.nl/nl/articles/4449174-sepa-machtiging-toevoegen-en-of-iban-met-incasso-machtiging-wijzigen>
- `9665410.html` pin `ea958ecd325f637c1cc35cc38c076d455ebe68447c4d108f97a337bdaf599bce` (114531 bytes as served)
  <https://support.congressus.nl/nl/articles/9665410-betalingen-ontvangen-en-verwerken>
- `18356268.html` pin `8cd2621b3c6b345a0295620c1bf8dedc32bbfa0f998010bbcd1e462d9fd9cfc2` (96687 bytes as served)
  <https://support.congressus.nl/nl/articles/18356268-inloggen-met-congressus-via-openid-connect>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Congressus kennisbank articles" row.
2. Run `scripts/checks/versions.sh`.
