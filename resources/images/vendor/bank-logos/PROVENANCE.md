<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->
<!-- This file describes third-party material; each logo stays the trade mark of its bank. -->

# Provenance: bank logos

Fetched verbatim by `scripts/vendor/bank-logos.sh`. Never edit a logo; move
its row in docs/VERSIONS.md and re-run the script.

- Fetched: 2026-12-19
- What it is for: the logo next to a bank account of the vereniging, picked
  by the bank code of its Dutch IBAN (`resources/js/components/bank-logo.tsx`)
- Terms: each logo is a trade mark of its bank, and no bank grants a licence.
  OpenCash shows it only to identify the bank that holds an account,
  unaltered, which Directive (EU) 2015/2436 art. 14(1)(c) and BVIE art. 2.23
  allow as referential use (owner decision of 2026-12-19 on #911).
- Source: the bank's own brand page where it has one, otherwise the icon its
  own website serves.

## Logos

- Bank logo ING: https://www.ing.com/webfiles/1796242409331/images/favicon.ico, `ing.ico`, sha256 `86483564da4610e45ac9e334441da9f13dc13dc84d03b92c5ca76143d1325769`
- Bank logo ABN AMRO: https://www.abnamro.nl/nl/owa/static//favicon.ico, `abn-amro.ico`, sha256 `01bc948b5680da4b23ecfc7d56077f5e4b714816b8156aac020da134a2afc0f7`
- Bank logo Rabobank: https://bankieren.rabobank.nl/favicon.ico, `rabobank.ico`, sha256 `b86ac50a7507b2400e38998821134cdefa356249e65508c2b44ff7b95142230f`
- Bank logo bunq: https://static.bunq.com/framer/brand/bunq-logo-files-PNG-SVG.zip, `bunq.svg`, sha256 `d731a1c82293edc85c337eea1cdc393b10c95bd46c2f03c52da876eb77a03786`
- Bank logo Triodos: https://www.triodos.nl/webfiles/1797491077787/static/img/svg/favicon.svg, `triodos.svg`, sha256 `eab784fd36fc4941218afab2ca728db46e20d2f1565598ead75aeabb6944856b`
- Bank logo ASN Bank: https://www.asnbank.nl/static/design/6707989A-E4D1-458C-95A6-F399A91416CE-fsm/rel/apple-touch-icon/apple-icon-180x180.png?random=0C8B, `asn-bank.png`, sha256 `09cfb51d65c3678b982018e746ff22e920bb12f11adc0c96fed942c5ae5161ff`
- Bank logo Knab: https://www.knab.nl/favicon.ico, `knab.ico`, sha256 `720b8b1a3ad5b7b53c9d0a9d7431e9e920e7e76030e6a7ffd2652bc90933a3c6`

## Refresh

1. Open the bank's site, find the file it serves now, and read what changed.
2. Move the `Bank logo` row of docs/VERSIONS.md to the new URL and sha256,
   then run this script and `scripts/checks/versions.sh`.
