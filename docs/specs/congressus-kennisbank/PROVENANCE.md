<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Congressus kennisbank articles (cache only)

- Source: the Congressus help centre, <https://support.congressus.nl/nl/>,
  the articles `docs/ARCHITECTURE.md` 4.4, 4.5 and question 11 cite as
  "kennisbank <number>": sign-in with OpenID Connect, the OAuth2 app, the
  scopes, `acr` and `amr`, two-step verification, the API and its keys,
  the difference between the API and sign-in, webhooks, users and the
  rights of user groups, folders and groups, handing over the board,
  SEPA mandates and payments; and one Congressus
  discovery document, of a vereniging
  website that serves it publicly, for the endpoints, the scopes and the
  algorithms a Congressus issuer announces (`docs/ARCHITECTURE.md` 4.4,
  #45)
- Licence: none stated on the articles; Congressus's terms reserve all
  rights (`docs/specs/congressus-api/PROVENANCE.md`), so they are cache
  only. An article has no version, so its pin is the hash of its text
  on the fetch date; the discovery document is pinned on its bytes.
- Fetched: 2026-12-19 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/congressus-kennisbank/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `1f1831d40cf92de98f49971cbc772bd7359c6c0183406e1c46994d49b9b647d6`
  (the "Congressus kennisbank articles" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `1163422.html` pin `18ab1abda559744af45b8dcb276bf80f9bbd0644e2b38e87463d3cdf9304ba15` (99840 bytes as served)
  <https://support.congressus.nl/nl/articles/1163422-authenticatie-in-twee-stappen-instellen>
- `1722960.html` pin `3473148ccc5ced70ea1d49438f6ab5fc776fdab51ca5530cc10490147cb9dd43` (106419 bytes as served)
  <https://support.congressus.nl/nl/articles/1722960-mappen-en-groepen-indelen-toevoegen-en-bewerken>
- `1744723.html` pin `6f2b7513b87256128099beb8253309d3d07a9316e8fc8ee145de7c5168f5677c` (84080 bytes as served)
  <https://support.congressus.nl/nl/articles/1744723-groep-toevoegen-aan-je-webpagina>
- `1770842.html` pin `2c9583f05fa5e524ae4c1fd2bb381b8a93fb79e0e8c1f3d5123a854ffa0901dc` (94281 bytes as served)
  <https://support.congressus.nl/nl/articles/1770842-gebruikers-en-gebruikersgroepen>
- `1770865.html` pin `0ef5c40d99b0ea8a2e97209185883909e298cc3fe6aac5cdf23d68174d46c00e` (112140 bytes as served)
  <https://support.congressus.nl/nl/articles/1770865-rechten-van-gebruikersgroepen>
- `2579854.html` pin `2f7fa90576bc9d5476629d92392fa6604e4aeba915903f4fc30f4feb06d0344c` (84599 bytes as served)
  <https://support.congressus.nl/nl/articles/2579854-introductie-inloggen-met-congressus-oauth2-en-openid-connect>
- `2579968.html` pin `2ebf84cde611f4082ab41b2d603460b8da33de89b3b8cb33493e5487a5609776` (98075 bytes as served)
  <https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen>
- `2637210.html` pin `99d51913d457668ef7abb3dd9275bd1999b3796e89995d9083eca0ff75f4f3b1` (109376 bytes as served)
  <https://support.congressus.nl/nl/articles/2637210-welke-scopes-zijn-er-beschikbaar>
- `2743284.html` pin `68915ef3d04005680c0c0af4ebe5d3c4f33b0377702691a42f34ca0ec000258d` (131440 bytes as served)
  <https://support.congressus.nl/nl/articles/2743284-hoe-verloopt-inloggen-met-congressus>
- `2781235.html` pin `e40e15f7ef616d9e8bc97788d00736d4d863dd6473f1198070467377ecd1a05c` (80127 bytes as served)
  <https://support.congressus.nl/nl/articles/2781235-introductie-congressus-api>
- `2781242.html` pin `3e95eb44ab0a75dd579f960a643dc61ddbfeae9f5f5c5f0585397b85b4ed651d` (88687 bytes as served)
  <https://support.congressus.nl/nl/articles/2781242-toegang-tot-de-congressus-api>
- `2781282.html` pin `a4312e7ab742a931b664fbe3e83e58a6a350f5017ca0bdffa9e7b4b1022aa0d0` (79178 bytes as served)
  <https://support.congressus.nl/nl/articles/2781282-api-documentatie>
- `2781292.html` pin `20e88e3f9b0714e744563a02eff64ad156819a2a82bd802a5f18398d902ed6cb` (83089 bytes as served)
  <https://support.congressus.nl/nl/articles/2781292-wat-is-het-verschil-tussen-de-congressus-api-en-inloggen-met-congressus-oauth2-en-openid-connect>
- `4449174.html` pin `9bbd0c29e63aa6c7349188b8c96bdc875d9eb2f839d53342cd82c41b96940621` (99977 bytes as served)
  <https://support.congressus.nl/nl/articles/4449174-sepa-machtiging-toevoegen-en-of-iban-met-incasso-machtiging-wijzigen>
- `4860333.html` pin `4a264dc7991453db0181077643ec0bf14256bd7f1a728cc248e0ccaee272d291` (99833 bytes as served)
  <https://support.congressus.nl/nl/articles/4860333-een-creditfactuur-maken>
- `6087302.html` pin `2439a3060246f4b0ec6f3250264b51c31782f9ca525c628b17679037f0feaa66` (90092 bytes as served)
  <https://support.congressus.nl/nl/articles/6087302-je-mollie-account-koppelen-aan-congressus>
- `7924344.html` pin `f4dc1494de7c5fbcb56b4cab84a66997933cab99f02f02a40bb6cb8b9ee94987` (90176 bytes as served)
  <https://support.congressus.nl/nl/articles/7924344-ga-je-je-congressus-beheer-overdragen-maak-je-eigen-checklist>
- `9665410.html` pin `7e03ec115029d9d71d64b51e3dc1aee63a83d4e83a7c980be291b2b33c1becf8` (114555 bytes as served)
  <https://support.congressus.nl/nl/articles/9665410-betalingen-ontvangen-en-verwerken>
- `18356268.html` pin `89d39ef841cb8fb87ac992243b0ed75c35f92ef6f64ae417bfee662e40ebe9d8` (96687 bytes as served)
  <https://support.congressus.nl/nl/articles/18356268-inloggen-met-congressus-via-openid-connect>
- `18930796.html` pin `870351f36dbe53094f1939b096e519abe9884abc1d87642a9ea891c214ad1b4e` (93939 bytes as served)
  <https://support.congressus.nl/nl/articles/18930796-webhooks>
- `discovery/www.histos.nl.json` pin `2b15abaf1c2c991e41d45a78016a84f01042686bd5c15a5eef124c397cdee539` (1050 bytes as served)
  <https://www.histos.nl/.well-known/openid-configuration>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Congressus kennisbank articles" row.
2. Run `scripts/checks/versions.sh`.
