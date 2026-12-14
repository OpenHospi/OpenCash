<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: Belastingdienst guidance and ODB specifications

Vendored verbatim by `scripts/vendor/belastingdienst.sh`. Never edit a file
here: change the pin and re-run the script.

- Source: <https://www.belastingdienst.nl/> (guidance pages) and
  <https://odb.belastingdienst.nl/> (Ondersteuning Digitaal Berichtenverkeer,
  the documentation for software that files through Digipoort)
- Fetched: 2026-12-14
- Pages: 34, each pinned by URL and sha256 in
  the script; their tree digest is the "Belastingdienst guidance pages" row
- Licence: CC0 1.0 for text. The Belastingdienst copyright page
  (vendored as `pages/copyright.html`), read on 2026-12-14: "Op de tekst
  van belastingdienst.nl is de Creative Commons Zero verklaring (CC0 Public
  Domain) van toepassing. Dit betekent dat u de inhoud mag kopiëren,
  aanpassen en verspreiden, zowel voor commerciële als niet-commerciële
  doeleinden. Tenzij bij een bepaald onderdeel anders staat vermeld." and
  "De CC0-verklaring geldt niet voor foto's, video's, infographics en alle
  andere vormen van beeld op deze website." Reuse must never suggest the
  Belastingdienst reviewed or approved our version. The ODB copyright page
  (vendored as `pages/odb-copyright.html`): "Op de tekst van deze website
  is de Creative Commons Zero verklaring (CC0 Public Domain) van
  toepassing. Dit betekent dat wij elke vorm van hergebruik van de tekst
  toestaan, tenzij bij een bepaald onderdeel anders staat vermeld." No
  vendored member states other terms. The HTML pages only reference images
  (the logo, screenshots) and none is vendored; the ODB PDFs embed images,
  so the PDFs and the nested ZIPs stay in `.vendor-cache/belastingdienst/` and are never
  committed.
- Status: guidance, not law. Where a page and the law in
  `docs/specs/wetten-overheid/` differ, the law governs and the difference
  is an issue to raise.

## Pages

- `pages/copyright.html` sha256 `3f429b0f777ac891fbecb6baab336e5f1079b53a243358fcb7541ed0a63a7f17`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/niet_in_enig_menu/prive/copyright>
- `pages/sv-index.html` sha256 `9a32786b88061c8a1abeddbc3590ea95d7776c5a04e3e3530a6517b9809be5bd`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/stichtingen_en_verenigingen>
- `pages/sv-belastingplicht.html` sha256 `643e84e199568ae6eaf6005fbe7c9f7463b3a1c49386cfb28275702d618d3f8b`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/belastingplicht/>
- `pages/sv-omzet-en-btw.html` sha256 `d435a090e7c383489f5629030b74abe790b24e79d3e02fe2f4dc20cebd8df020`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/omzet-en-btw/>
- `pages/sv-winst-en-vpb.html` sha256 `143859e70c20b5024ba40fc27e2820d741b3761a8b3b7dae440655d91ba535bd`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/winst-en-vennootschapsbelasting/>
- `pages/sv-vrijwilligers.html` sha256 `449c2f0ff729a45e5d86c7d4d5f6f9ed35d945a077c44a7aef958ea58a0e15eb`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/>
- `pages/sv-vrijwilligersregeling.html` sha256 `2c913b88fbf67e1eb4e410b726b9a8633993cf53539ed1e38650ab77bdfb30ce`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling>
- `pages/sv-giften.html` sha256 `749a4fb41866fb9521f8e119d892c63b72b5a1c93a159e6ec39b001025054912`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/giften-en-erfenissen/>
- `pages/sv-als-er-iets-verandert.html` sha256 `eefb93661b67d344ae90d80c102959f6bc9e855cc1873b80fc9d32fb08b12c70`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/als-er-iets-verandert/>
- `pages/sv-check.html` sha256 `afd59ef418770d2314832bb79f0235f5a3f31dc396c1e4aa398a2d692980f1ce`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/hulpmiddel-check-voor-stichtingen-en-verenigingen>
- `pages/vpb-belastingplicht.html` sha256 `1bfb2d1fc319ada797c7645b33d30d4e30edb3db66958310d9812710132c4028`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/>
- `pages/vpb-sv-wanneer-aangifte.html` sha256 `8a891c7d76634e845e5303e1ef5c54848e2d9232dbf727cdd56fcd1749b44474`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/wanneer_aangifte_vpb_doen>
- `pages/vpb-sv-vrijstelling.html` sha256 `671dace689dc24acf5ea7928289b8cd26261a845992f3916e78c2f77ff871168`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/vrijstelling>
- `pages/btw-berekenen.html` sha256 `6efbeb312bee4b8621a3f9ae7af1abbd9f812e82055a6a4fe545be8d80674cbd`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_berekenen_aan_uw_klanten/btw_berekenen_aan_uw_klanten>
- `pages/btw-tarief-diensten-9.html` sha256 `7ec996cce1c7f883cffff2c2bbe9a8d3dba1fd6cf843a1079e013665bcd5597f`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/diensten_9_btw/diensten_met_9_btw>
- `pages/btw-tarief-goederen-9.html` sha256 `996957c510b191018b55b2b21064d308e2e3aeea2335b958cff854eb5a9a0041`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/goederen_9_btw/goederen_met_9_btw>
- `pages/btw-vrijstellingen.html` sha256 `c1e5c324d49469ae17df70b3d2007def56911d34d3ba2bf0871c0baddf3abe2d`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstellingen>
- `pages/btw-vrijstelling-sport.html` sha256 `addd8c5cf31352c816b41b38879e457ac53dcdbdc2fb2679ab7bbbc44583c5f4`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sportorganisaties/vrijstelling_voor_sportorganisaties_en_sportclubs>
- `pages/btw-vrijstelling-fondsenwerving.html` sha256 `3c5215973224ca60eb519e1b0f7412c9bda566984931589532e9a73a3695e7be`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/fondsenwervende_activiteiten/vrijstelling_voor_fondsenwervende_activiteiten>
- `pages/btw-vrijstelling-kantines.html` sha256 `a3db9746dd661d842b038d91ef79ceb9bc06ead56aa4d240bbca6ffdb3f958f6`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_levering_eten_en_drinken_in_kantines_van_verenigingen_scholen_en_instellingen>
- `pages/btw-vrijstelling-sociaal-cultureel.html` sha256 `490411d779f5a5baa29c72e4a007da58671fc05e2b7405b440b921727782e45f`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sociaal_culturele_instellingen/vrijstelling_voor_sociaal_culturele_instellingen>
- `pages/btw-vrijstelling-kansspelen.html` sha256 `41cf07915a0093a5c24ad7d2b6bdcb5441a2b28a5f4e89347b8cefad3f004da1`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_kansspelen>
- `pages/btw-kor.html` sha256 `823e1ecc8d50e546abd969a7ac50b52c804a907c10a23a86d8a42518701f8fe3`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/kleineondernemersregeling>
- `pages/btw-kor-voorwaarden.html` sha256 `2b0b558b28b800ed09464a39125ebc2df1b5bb453f25ee8035f33f4846b155e0`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/kor-voorwaarden>
- `pages/btw-kor-meedoen.html` sha256 `dcce0cc21abab68ae6bc26026df829fca62f3806bdc505b794f5ae73e5370c89`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling>
- `pages/btw-aangiftetijdvak.html` sha256 `9a4b3b360f16edc6754ab6f6c94205c5b4f01ff65bbe1c4ae0a3748609c24113`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/wijziging-aangiftetijdvak-btw>
- `pages/btw-altijd-aangifte.html` sha256 `89d91636478650e2cd4e5324b244f230fb59bad33e9d983584da9605c98bc309`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/moet-ik-altijd-btw-aangifte-doen>
- `pages/btw-aangifte-invullen.html` sha256 `f4fc58ce8ce9a0a8925ab39d75b7e343a6bc0799dfb6236f817dd2fb987c5808`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/ik-moet-btw-aangifte-doen-hoe-vul-ik-die-in>
- `pages/btw-uiterste-data.html` sha256 `0d93c611a6dc883dd4f00982f2ccadbe0b18a423aba75fd7cec27cc3213f0bb8`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/uiterste-aangifte-en-betaaldatums>
- `pages/btw-id.html` sha256 `7f08510e7d89711e1ef6d1e41468c619ce013ec3ca0d566a361522b9a22ae10e`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/btw-identificatienummer-en-omzetbelastingnummer>
- `pages/administratie-bewaren.html` sha256 `cb58e3f3bb3d01bf8a6f59fe2e246f8ad37ae9c68d5c23158e30912336a5ebc0`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/hoelang-moet-u-gegevens-bewaren>
- `pages/administratie-opzetten.html` sha256 `d592f1dd9c0ac3b302dc7d4d912739356466cbae5ed762a24e1dca672de86003`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/een_administratie_opzetten>
- `pages/anbi-voorwaarden.html` sha256 `cf5127eb0f508aa0c14a8d35bfb93a44c5c3b30172adb68bc7fa2bbdaf4ff3b1`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/goede_doelen/algemeen_nut_beogende_instellingen/aan_welke_voorwaarden_moet_een_anbi_voldoen/>
- `pages/odb-copyright.html` sha256 `41dd219a1389ed0805b162ce9ab59fdf40b659b3379fb85613351c2496136208`
  <https://odb.belastingdienst.nl/copyright/>

## ODB packages

- Package Omzetbelasting-Aangifte-2026-NT20_20251210-v09: `https://odb.belastingdienst.nl/wp-content/uploads/2026/07/Omzetbelasting-Aangifte-2026-NT20_20251210-v09.zip` sha256 `17ef4a570522dac3d0a1119b384fb2844c6712a9d0b706f8fdcdb66f066b5c77` (2157559 bytes; cached as `.vendor-cache/belastingdienst/Omzetbelasting-Aangifte-2026-NT20_20251210-v09.zip`)
- Members digest Omzetbelasting-Aangifte-2026-NT20_20251210-v09: `f6a559b2585906b59c98ac57425776a68e5ab164d442170cacef0c0a46f79161` (9 of its 20 files committed;
  the PDFs, nested ZIPs and filing-only members stay cache only)
- Package Omzetbelasting-Aangifte-2027-NT21_20261209-v03: `https://odb.belastingdienst.nl/wp-content/uploads/2026/10/Omzetbelasting-Aangifte-2027-NT21_20261209-v03.zip` sha256 `39438ab94ad1a54a9786684964c4e1fdd588356c1893ee4fea6072d26ee9af08` (2156609 bytes; cached as `.vendor-cache/belastingdienst/Omzetbelasting-Aangifte-2027-NT21_20261209-v03.zip`)
- Members digest Omzetbelasting-Aangifte-2027-NT21_20261209-v03: `d733d3aa1df17ffbee656aa9d27df58107aa94026c67d5b3d58681a50df2889a` (9 of its 20 files committed;
  the PDFs, nested ZIPs and filing-only members stay cache only)
- Package VPB-Aangifte-2026-NT21_20261209-v06: `https://odb.belastingdienst.nl/wp-content/uploads/2026/11/VPB-Aangifte-2026-NT21_20261209-v06.zip` sha256 `9bd3d3c588eeca46dac31f0d99eeb64380a6afff1bb48d5d6c36e7708fbb3f1f` (12409729 bytes; cached as `.vendor-cache/belastingdienst/VPB-Aangifte-2026-NT21_20261209-v06.zip`)
- Members digest VPB-Aangifte-2026-NT21_20261209-v06: `14913ecfe71a0bdcc7120edd8bacc978f8bd9affaad183e058b403b87c60ad18` (12 of its 24 files committed;
  the PDFs, nested ZIPs and filing-only members stay cache only)

## Refresh

1. Pages: re-run the script; a changed page fails with its name. Read the
   change against `docs/rules-as-code.md`, update its sha256 in the script
   and the tree digest of the "Belastingdienst guidance pages" row.
2. ODB: read <https://odb.belastingdienst.nl/documentatie/> for a new
   version (vNN) of a pinned stream or the next tax year's stream, and add
   or move its `Belastingdienst ODB ...` row to the ZIP URL and sha256.
3. Run `scripts/vendor/belastingdienst.sh` and `scripts/checks/versions.sh`.
