<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: VIES btw-id validation contract (cache only)

Fetched by `scripts/vendor/vies.sh` into the git-ignored `.vendor-cache/vies/`.
**No copy may be committed**: this file is the only part of the corpus in
the tree, and `scripts/checks/versions.sh` fails when a copy reaches it.

- Source: the VIES service of the European Commission (DG TAXUD),
  <https://ec.europa.eu/taxation_customs/vies/>: the SOAP service
  `checkVatService` (and `checkVatTestService` for tests) and the REST
  service the OpenAPI document `swagger_publicVAT.yaml` describes
- Fetched: 2026-12-14
- What it is: the WSDL's own documentation, read on 2026-12-14: "The
  objective of this Internet site is to allow persons involved in the
  intra-Community supply of goods or of services to obtain confirmation of
  the validity of the VAT identification number of any specified person, in
  accordance to article 31 of Council Regulation (EC) No. 904/2010". VIES
  forwards each question to the member state's own register; it confirms a
  btw-id (`NL` + 9 digits + `B` + 2 digits), never an ob-nummer.
- Licence: none stated. Neither the WSDLs nor the OpenAPI document carry a
  notice; the VIES application shows its disclaimer only through
  JavaScript, which no automated client read on 2026-12-14. The Commission's
  general legal notice (<https://commission.europa.eu/legal-notice_en>)
  licenses "content owned by the EU on this website" under CC BY 4.0
  "Unless otherwise indicated", but it is not clear that it governs these
  service contracts, so by the rule of `.claude/rules/vendored-inputs.md`
  they are cache only. OPEN POINT: the owner may read the VIES disclaimer
  in a browser; if it confirms CC BY 4.0, move this corpus to vendored.

## Files

- File checkVatService.wsdl: sha256 `a5de093d23585cb3ff4d6c2a4367ba6003de48b428e30bb99548f2d184829279` (11628 bytes)
  <https://ec.europa.eu/taxation_customs/vies/checkVatService.wsdl>
- File checkVatTestService.wsdl: sha256 `e4486616e3b4c6132886b79327cf3df819f7bb91c90cbbe90863323628de878d` (9011 bytes)
  <https://ec.europa.eu/taxation_customs/vies/checkVatTestService.wsdl>
- File swagger_publicVAT.yaml: sha256 `f8e15e184c009da31bcceb01be494aaf79cbb6b8f770c1ec680695eadd8848d5` (5233 bytes)
  <https://ec.europa.eu/assets/taxud/vow-information/swagger_publicVAT.yaml>

## Refresh

1. Fetch the three URLs above and compare; the REST contract is the one
   the Commission develops further.
2. Move the `VIES ...` rows to the new sha256.
3. Run `scripts/vendor/vies.sh` and `scripts/checks/versions.sh`.
