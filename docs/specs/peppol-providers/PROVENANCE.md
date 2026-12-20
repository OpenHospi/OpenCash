<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Peppol service provider documentation (cache only)

- Sources: Recommand (BRBX BV): the OAuth, receiving-documents and webhook
  guides of <https://docs.recommand.eu/>, the Netherlands page, the data
  processing agreement, the subprocessor list, the security page and the
  pricing page of <https://recommand.eu/>; Billit NV: the OAuth FAQ and the
  Peppol inbox reference of <https://docs.billit.be/>, the Dutch prices and
  the subprocessor list of <https://www.billit.eu/>; B2Brouter: the API
  introduction and the prices; eConnect: the prices and the developer
  getting-started page
- What it is read for: the choice of the providers OpenCash supports first
  (`docs/research/peppol-providers.md`, #1155)
- Licence: none of these sites grants reuse of its text, so it is cache
  only.
- Fetched: 2026-12-20 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/peppol-providers/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `616ca8a871a22a2524775b0000b08d222ac2ed4717e0c3e2f49600b377fe2844`
  (the "Peppol service provider documentation" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `recommand/docs-oauth.html` pin `2fe178d34427a50346002fa251fbc33d9be42323045aaa9097a6aac9c53779d4` of its first `<main>` (228660 bytes as served)
  <https://docs.recommand.eu/docs/oauth>
- `recommand/docs-receiving-documents.html` pin `bba902ed95f0980b3459b6ae1344867b6ec7af81e998b87366ae891e5808b6e2` of its first `<main>` (429087 bytes as served)
  <https://docs.recommand.eu/docs/receiving-documents>
- `recommand/docs-working-with-webhooks.html` pin `4d84f5a66d67328f9ec810980c363446cd4ef9691b2f87b53beb79ef8fd3eb76` of its first `<main>` (630501 bytes as served)
  <https://docs.recommand.eu/docs/working-with-webhooks>
- `recommand/countries-netherlands.html` pin `5654ec00b4481aa59ae1a348e60143eea70fa4fb5c831571bd3360eb70c6b53a` of its first `<main>` (276427 bytes as served)
  <https://recommand.eu/en/countries/netherlands>
- `recommand/legal-dpa.html` pin `6d0a45a3ac0a2b3036936bc0181572b2803bcdcb14c85a80c728fd3754ffe6f9` of its first `<main>` (284327 bytes as served)
  <https://recommand.eu/en/legal/dpa>
- `recommand/legal-subprocessors.html` pin `18be130f216474912e67698142e66a042afc7c66b0e9e158c2770c7e214369df` of its first `<main>` (265865 bytes as served)
  <https://recommand.eu/en/legal/subprocessors>
- `recommand/security.html` pin `92b2b986b0a9235c28026274503ef02597af47e6644e39201578d24e7281dbb1` of its first `<main>` (260857 bytes as served)
  <https://recommand.eu/en/security>
- `recommand/pricing.html` pin `c6c5c2bff80c074c5392abdd0ca0a984208ef930b0d24dc80f72027fac171f0c` of its first `<main>` (274613 bytes as served)
  <https://recommand.eu/en/pricing>
- `billit/docs-oauth-faq.html` pin `c5d2dc6726dacb6478a6dae9190323d8456697b1bc4ce883cb809a99e675f2fb` of its first `<main>` (328187 bytes as served)
  <https://docs.billit.be/docs/oauth-faq>
- `billit/reference-peppol-getinbox.html` pin `af3cc8dfa7b01473b7283b3babae5bba48fdd02ca4db9f3c3696e242c6eb2ecd` (201154 bytes as served)
  <https://docs.billit.be/reference/peppol_getinbox-1>
- `billit/prijzen-nl.html` pin `d7312921fbf295379f18f7ad5544fd90cb9456db6031c6fca2731c37c6f20788` (152454 bytes as served)
  <https://www.billit.eu/nl-nl/prijzen/>
- `billit/sub-processors-billit-nv.html` pin `94d76cee971d66e8b2c2ab7a12fdc0f71772f574c3fe9c8a88a87b7d40da441d` (107399 bytes as served)
  <https://www.billit.eu/en-int/legal-info/sub-processors/sub-processors-billit-nv/>
- `b2brouter/docs-introduction.html` pin `f84011957cd9dcd64f8380ebf6897013ac95e69b657b1e208e1781f5cdcbd20b` of its first `<main>` (131080 bytes as served)
  <https://docs.b2brouter.net/en/developers/start-using-our-api/introduction>
- `b2brouter/prijzen.html` pin `b665f25f45c3d073c93f5378c92f220ee328345713817db8310ab0c29c3fd1c2` of its first `<main>` (143399 bytes as served)
  <https://www.b2brouter.net/be/nl/prijzen/>
- `econnect/prijzen.html` pin `88a7330b5aed3b0806d9b04e87e01ea9112a321bbb78f7f6bc1b767c0ea3b680` of its first `<main>` (120557 bytes as served)
  <https://econnect.eu/nl/prijzen>
- `econnect/docs-getting-started.html` pin `e4505f402bea1b586577331f8a831614f88ff0a362c5e0108155f8a2e7a27427` (81724 bytes as served)
  <https://econnect.eu/en/docs/developers/getting-started>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Peppol service provider documentation" row.
2. Run `scripts/checks/versions.sh`.
