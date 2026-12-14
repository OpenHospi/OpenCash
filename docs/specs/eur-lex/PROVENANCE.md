<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: EU legal acts (Official Journal, Dutch)

Vendored verbatim by `scripts/vendor/eur-lex.sh`. Never edit a file here:
change its `EU CELEX ...` row in docs/VERSIONS.md and re-run the script.

- Source: the Cellar repository of the Publications Office of the EU
  (<https://publications.europa.eu/resource/>), which EUR-Lex (<https://eur-lex.europa.eu/>) publishes
  from; each file is the Dutch XHTML manifestation of the act as first
  published in the Official Journal (not a consolidated version)
- Pinned by: Cellar manifestation URL + sha256, one row per act
- Fetched: 2026-12-14
- Files: 5
- Tree digest: `6f748a4e1733d20a654b0cb22a0c992328b75b9b832f8afb702e6e2090e601c5`
- Licence: reuse is authorised. Commission Decision 2011/833/EU (CELEX
  32011D0833, vendored here), art. 6 lid 1, read on 2026-12-14: "Documenten
  voor hergebruik worden ter beschikking gesteld zonder dat hiervoor een
  verzoek moet worden ingediend, tenzij anders is bepaald en zonder
  beperkingen of, indien van toepassing met een open vergunning", with the
  conditions of art. 6 lid 2: "de verplichting voor de hergebruiker om de
  bron van de documenten te vermelden" and "de verplichting de
  oorspronkelijke betekenis of boodschap van de documenten niet te
  wijzigen". The Commission's legal notice
  (<https://commission.europa.eu/legal-notice_en>, read on 2026-12-14):
  "Unless otherwise indicated (e.g. in individual copyright notices),
  content owned by the EU on this website is licensed under the Creative
  Commons Attribution 4.0 International (CC BY 4.0) licence". Source:
  © European Union, <https://eur-lex.europa.eu/>; the copies are
  unmodified. OPEN POINT: the EUR-Lex legal notice itself
  (<https://eur-lex.europa.eu/content/legal-notice/legal-notice.html>)
  could not be read by an automated client on 2026-12-14 (bot challenge);
  the owner should read it in a browser and confirm, and the acts revert to
  cache only if it says otherwise. Only the Official Journal is authentic;
  later corrigenda and amendments are not in these files.

## Files

- CELEX 32016R0679, van 27 april 2016 (L_2016119NL.01000101.xml): `32016R0679.nl.xhtml` sha256 `47da4f0697695d87067c6a2ed58659768adce12b0657da9efc51c3a8a305f37d` (836229 bytes)
  <https://publications.europa.eu/resource/cellar/3e485e15-11bd-11e6-ba9a-01aa75ed71a1.0017.03/DOC_1>
- CELEX 32015L2366, van 25 november 2015 (L_2015337NL.01003501.xml): `32015L2366.nl.xhtml` sha256 `a7652a2fd15843a68cff9a51945714868a3f55700f50a83ea6af39db5a2281bc` (894165 bytes)
  <https://publications.europa.eu/resource/cellar/dd85ef2e-a953-11e5-b528-01aa75ed71a1.0016.03/DOC_1>
- CELEX 32018R0389, van 27 november 2017 (L_2018069NL.01002301.xml): `32018R0389.nl.xhtml` sha256 `e852023ae4b742e0d708b637b6683a6628d56cdf2c261ec6ad5beb3fcfed5a9f` (193273 bytes)
  <https://publications.europa.eu/resource/cellar/28c2f705-268d-11e8-ac73-01aa75ed71a1.0016.03/DOC_1>
- CELEX 32010R0904, van 7 oktober 2010 (L_2010268NL.01000101.xml): `32010R0904.nl.xhtml` sha256 `3e5bc8005de1e746220c110d5dcbac1456f5fe19b9650256b46469d234237ba0` (197558 bytes)
  <https://publications.europa.eu/resource/cellar/aa43e4f2-2557-4db6-b774-9e732f091a43.0022.02/DOC_1>
- CELEX 32011D0833, van 12 december 2011 (L_2011330NL.01003901.xml): `32011D0833.nl.xhtml` sha256 `f043f4db74063779555f4dd4cfdfa219c31c2a6ca66c9c35310eade43e161bc7` (47309 bytes)
  <https://publications.europa.eu/resource/cellar/cb76d4a0-c886-40bd-99d7-8db018a723d0.0011.03/DOC_1>

## Refresh

1. Look up the act on EUR-Lex for corrigenda, amendments or a consolidated
   version the rules need, and resolve the Dutch XHTML manifestation with
   `curl -sI -H 'Accept: application/xhtml+xml' -H 'Accept-Language: nld'
   https://publications.europa.eu/resource/celex/<CELEX>`.
2. Move the `EU CELEX ...` row to that URL and its sha256.
3. Run `scripts/vendor/eur-lex.sh` and `scripts/checks/versions.sh`.
