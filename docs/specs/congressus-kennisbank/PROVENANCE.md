<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Congressus kennisbank articles (cache only)

- Source: the Congressus help centre, <https://support.congressus.nl/nl/>,
  the articles `docs/ARCHITECTURE.md` 4.4, 4.5 and question 11 cite as
  "kennisbank <number>": sign-in with OpenID Connect, the OAuth2 app, the
  scopes, `acr` and `amr`, two-step verification, API keys, SEPA mandates
  and payments; and one Congressus discovery document, of a vereniging
  website that serves it publicly, for the endpoints, the scopes and the
  algorithms a Congressus issuer announces (`docs/ARCHITECTURE.md` 4.4,
  #45)
- Licence: none stated on the articles; Congressus's terms reserve all
  rights (`docs/specs/congressus-api/PROVENANCE.md`), so they are cache
  only. An article has no version, so its pin is the hash of its text
  on the fetch date; the discovery document is pinned on its bytes.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/congressus-kennisbank/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `918371962047d3bd0465de06d966c059e28821e53dc96a0c2fbee1c1c191b3bb`
  (the "Congressus kennisbank articles" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `1163422.html` pin `18ab1abda559744af45b8dcb276bf80f9bbd0644e2b38e87463d3cdf9304ba15` (99846 bytes as served)
  <https://support.congressus.nl/nl/articles/1163422-authenticatie-in-twee-stappen-instellen>
- `2579968.html` pin `2ebf84cde611f4082ab41b2d603460b8da33de89b3b8cb33493e5487a5609776` (98075 bytes as served)
  <https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen>
- `2637210.html` pin `99d51913d457668ef7abb3dd9275bd1999b3796e89995d9083eca0ff75f4f3b1` (109376 bytes as served)
  <https://support.congressus.nl/nl/articles/2637210-welke-scopes-zijn-er-beschikbaar>
- `2743284.html` pin `68915ef3d04005680c0c0af4ebe5d3c4f33b0377702691a42f34ca0ec000258d` (131440 bytes as served)
  <https://support.congressus.nl/nl/articles/2743284-hoe-verloopt-inloggen-met-congressus>
- `2781242.html` pin `3e95eb44ab0a75dd579f960a643dc61ddbfeae9f5f5c5f0585397b85b4ed651d` (88687 bytes as served)
  <https://support.congressus.nl/nl/articles/2781242-toegang-tot-de-congressus-api>
- `4449174.html` pin `9bbd0c29e63aa6c7349188b8c96bdc875d9eb2f839d53342cd82c41b96940621` (99959 bytes as served)
  <https://support.congressus.nl/nl/articles/4449174-sepa-machtiging-toevoegen-en-of-iban-met-incasso-machtiging-wijzigen>
- `4860333.html` pin `4a264dc7991453db0181077643ec0bf14256bd7f1a728cc248e0ccaee272d291` (99845 bytes as served)
  <https://support.congressus.nl/nl/articles/4860333-een-creditfactuur-maken>
- `6087302.html` pin `2439a3060246f4b0ec6f3250264b51c31782f9ca525c628b17679037f0feaa66` (90104 bytes as served)
  <https://support.congressus.nl/nl/articles/6087302-je-mollie-account-koppelen-aan-congressus>
- `9665410.html` pin `7e03ec115029d9d71d64b51e3dc1aee63a83d4e83a7c980be291b2b33c1becf8` (114537 bytes as served)
  <https://support.congressus.nl/nl/articles/9665410-betalingen-ontvangen-en-verwerken>
- `18356268.html` pin `89d39ef841cb8fb87ac992243b0ed75c35f92ef6f64ae417bfee662e40ebe9d8` (96687 bytes as served)
  <https://support.congressus.nl/nl/articles/18356268-inloggen-met-congressus-via-openid-connect>
- `discovery/www.histos.nl.json` pin `2b15abaf1c2c991e41d45a78016a84f01042686bd5c15a5eef124c397cdee539` (1050 bytes as served)
  <https://www.histos.nl/.well-known/openid-configuration>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Congressus kennisbank articles" row.
2. Run `scripts/checks/versions.sh`.
