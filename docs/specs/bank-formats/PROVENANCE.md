<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream terms. -->

# Provenance: bank statement format sources

Fetched verbatim by `scripts/vendor/bank-formats.sh` into the git-ignored
`.vendor-cache/bank-formats/`. Never commit a copy and never edit it.

- Source: the ISO 20022 message schemas (<https://www.iso20022.org/>), the
  Betaalvereniging Nederland implementation guide for camt.053.001.02, and
  the format descriptions and samples ABN AMRO, de Volksbank (ASN Bank, SNS,
  RegioBank), Triodos, ING and Rabobank publish for business accounts
- Editions, each as the document states it, or its PDF dates where it
  states none: camt.053.001.02 (2009) and camt.053.001.08 (2019) XSDs; the Bank
  Transaction Codes external code sets, Version 8.0 (November 2025);
  BVN IG v2.0 (June 2016) and v1.1 (October 2013); ABN AMRO addendum v1.5
  (July 2015) and its sample file (2013-10-30); ASN Bank (no edition, PDF
  of 2022-05-16), SNS 8.4735.00 (30-07-2024), RegioBank (26-07-2024);
  Triodos (no edition, PDF of 2014-04-10, modified 2019-11-22); ING
  CAMT.053 v2 (March 2025), v8 CGI (2025-05-26), MT940/MT942 v6.0
  (2023-08-01), Codification Annex (2026-03-02), CAMT v2 samples (PDF of
  2026-10-28), v8 sample, MT940 samples (PDF of 2025-08-18); Rabobank
  CAMT.053 v1.5.4 (February 2021, camt.053.001.02), transaction sort codes
  (February 2024), SWIFT FileAct samples (2024)
- Pin: the cache tree digest below; no URL is versioned, so the script
  refuses a fetch whose bytes moved
- Fetched: 2026-12-17
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/bank-formats/`): `b19dbd6c37575c540ab157e0b779d54eb95677ef947a4123aa381efa8f3b90f6`
- Licence: none granted. The ISO 20022 schemas fall under the ISO 20022
  terms of use; every bank document carries its bank's copyright or no terms
  at all, and the Betaalvereniging guide carries a disclaimer only. No copy
  is committed (mode `cache`).
- Samples are regression signals only; fixtures are synthetic and built to
  the descriptions.
- Not here: Qonto publishes no format description; the owner supplies the
  one Qonto sent (#48). bunq publishes none for its MT940 export. The
  MT940 descriptions of the other banks come with the MT940 reader.

## Files

- `iso20022/camt.053.001.02.xsd` sha256 `d664afd198d1f36386a14e2bfd0505c80c1291a5357d8132aa6ab5443a6f2f3d`, from <https://www.iso20022.org/sites/default/files/documents/messages/camt/schemas/camt.053.001.02.xsd>
- `iso20022/camt.053.001.08.xsd` sha256 `338e9cb0c9989b5181802a7b773eece070d6815fc9d6483ac0579117bc24ccba`, from <https://www.iso20022.org/sites/default/files/documents/messages/camt/schemas/camt.053.001.08.xsd>
- `iso20022/btc-external-code-sets.docx` sha256 `fd760fd7ca91363b2fcf300efc501624597bec297a252e81a24106ae026b21d3`, from <https://www.iso20022.org/sites/default/files/media/file/BTC_ExternalCodeListDescription_Nov2025.docx>
- `betaalvereniging/IG-camt053-v2.0.pdf` sha256 `759fc2d16468515dff874335e99eb24047e5441db211f86fd1e8ab7ecc073772`, from <https://www.betaalvereniging.nl/wp-content/uploads/2025/11/IG-Bank-to-Customer-Statement-CAMT-053-v2.0.pdf>
- `betaalvereniging/IG-camt053-v1.1.pdf` sha256 `0d121e7165d8b5c4754a1a907e140486a7f07c8577242321fc90d92d549153dc`, from <https://www.betaalvereniging.nl/wp-content/uploads/2025/11/IG-Bank-to-Customer-Statement-CAMT-053-v1-1.pdf>
- `abn-amro/camt053-addendum.pdf` sha256 `30324f589669c16f3d243adea7006a79f91d73a1535db260cba0e573a8056169`, from <https://assets.abnamro.com/api/public/content/addendum-on-the-xmk-message-bank-to-customer-statement.pdf>
- `abn-amro/camt053-sample.zip` sha256 `c06af1d379d65dcc7e74dc754b9bc601a18d15e744cf599f16e4a4ae7aa70089`, from <https://www.abnamro.nl/nl/media/CAMT053-voorbeeldbestand_tcm16-75146.zip>
- `volksbank/asn-camt053.pdf` sha256 `089d50edb3e7fe9d1e4a17c8b8e91acdce9875dd2285f8d3911261ad8ed7c659`, from <https://www.asnbank.nl/downloads/formaatbeschrijving-camt053.html>
- `volksbank/sns-camt053.pdf` sha256 `e8023db3fb49aec7073acd29f225b5230e2d2a7db5a7e94375da00e3f5318f85`, from <https://www.snsbank.nl/particulier/support/download-tonen-op-pagina/sns-formaatbeschrijving-camt053.html>
- `volksbank/regiobank-camt053.pdf` sha256 `60db0d3799a7fb3bc4f4be5deda33ab309dc1522d890edebc0ab757879023c5c`, from <https://www.regiobank.nl/downloads/technische-specificaties-van-camt.053.html>
- `triodos/camt053.pdf` sha256 `d01edc386044f2df7271125f68ea1592704c7683786522f6cbae5187bc69988c`, from <https://www.triodos.nl/downloads/camt053-formaatbeschrijving?id=78266bc3bd46>
- `ing/camt053-v2.pdf` sha256 `02cd497b26e5e7299e1b18ecd48e6611c3f4eb811be1e2147e487fb6ff1698a6`, from <https://assets.ing.com/m/4ec4044b9f46788a/original/ING_Format_Description_-CGI_version-_CAMT_053_001_02-March-25.pdf>
- `ing/camt053-v8.pdf` sha256 `f8e4a287004373e5afbd95fa393e7efb168a128018a53232950b382550436b00`, from <https://assets.ing.com/m/42125763e495edce/original/Camt_v8_CGI_Specifications_camt_053_001_08-_BankToCustomerStatementV08_20250526_1409-xlsx.pdf>
- `ing/mt940-mt942.pdf` sha256 `4ef205338b86226bba96a018aa0eff0c62e4ccd3e9bd5388d80b95d04a3589af`, from <https://assets.ing.com/m/3e1f3e9e469d92fc/original/ING-Format-Description-Structured-MT940-MT942-Version-4-Strategic-v6-0-dd-01Aug2023.pdf>
- `ing/camt053-v2-samples.pdf` sha256 `135f95b24346551df5ce2ac1fbf4dbe4d42a32757a431b1690d6af4f9d0af19f`, from <https://assets.ing.com/asset/1beec6bb-4d01-46ff-b919-16286b286c1c/Sample-FIles-CAMT-v2.pdf>
- `ing/camt053-v8-sample.xml` sha256 `8da7a944c027e395b738e93036a037789c77ccc5deb2d70e4ecaedd175de9fe3`, from <https://assets.ing.com/m/7250f7bbf11854a4/original/CAMT-053-v8-Sample.xml>
- `ing/mt940-samples.pdf` sha256 `d128591b09797433433f1c595ea8f29caf9c6f5b0866a162ac1491cf63a1acd4`, from <https://assets.ing.com/m/33b5fb41d9d72026/original/Sample-Files-MT940.pdf>
- `ing/codification-annex.pdf` sha256 `85b62cb275524b243565f525eaf8a5d6d04f09fc8a004af935c64a16ee0fe14e`, from <https://assets.ing.com/m/3235595966a614f9/original/Codification-Annex-ING-update-2026-03-02.pdf>
- `rabobank/camt053.pdf` sha256 `b10582ab3525ae026eb0680b702cc20c0d441f7b269c989510489c56d0baa571`, from <https://media.rabobank.com/asset/c52f6b6c-47b0-43bc-b929-a1f53e8e0819/Format-description-CAMT-053.pdf>
- `rabobank/transaction-sort-codes.xlsx` sha256 `baa508c63de7060fab75983ebe39bc4c540339025cc62e92f2878eab2a6e9317`, from <https://media.rabobank.com/asset/3673705e-9384-4db9-915f-a05752570a20/Transaction-sort-codes_Feb24.xlsx>
- `rabobank/samples.zip` sha256 `8721c44a289abd4a83150bc57297e5d3aa84696c8a48fd7de5248562756fdda5`, from <https://media.rabobank.com/m/43178a713aab26b8/original/Sample-files-SWIFT-FileAct-2024.zip>

## Refresh

1. Re-run the script; when it refuses, it prints the hash of every file.
   Read what changed in the file whose hash moved.
2. Move the "Bank statement format sources" row of docs/VERSIONS.md to the
   new digest, re-run, and run `scripts/checks/versions.sh`.
