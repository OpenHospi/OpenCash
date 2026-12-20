<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: Belastingdienst guidance and ODB specifications

Vendored verbatim by `scripts/vendor/belastingdienst.sh`. Never edit a file
here: change the pin and re-run the script.

- Source: <https://www.belastingdienst.nl/> and
  <https://stichtingenvereniging.belastingdienst.nl/> (the Stichting en
  Vereniging Loket; guidance pages) and <https://odb.belastingdienst.nl/> (Ondersteuning Digitaal Berichtenverkeer,
  the documentation for software that files through Digipoort); a page of an
  earlier year from its dated capture on <https://web.archive.org/>, as served
  by the Belastingdienst on the capture date
- Fetched: 2026-12-20
- Pages: 47, each pinned by URL and sha256 in
  the script; their tree digest is the "Belastingdienst guidance pages" row. Each sha256 and
  the tree digest hash the page with the value of its WordPress nonce
  (`"nonce":"..."`) and the value of every `ver` query of an asset
  link (`style.css?ver=...`) blanked, because the WordPress sites rotate
  that nonce and move those versions with each plugin or theme update
  between fetches of the same text; the files are the bytes as served on
  the fetch date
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
  toestaan, tenzij bij een bepaald onderdeel anders staat vermeld." The
  Stichting en Vereniging Loket's copyright page (vendored as
  `pages/sv-copyright.html`), read on 2026-12-17, states the same
  sentence for its own text. No vendored member states other terms; the PDFs of the XAF package state
  "© XML Platform" and stay cache only like every PDF. The HTML pages only reference images
  (the logo, screenshots) and none is vendored; the ODB PDFs embed images,
  so the PDFs and the nested ZIPs stay in `.vendor-cache/belastingdienst/` and are never
  committed.
- Status: guidance, not law. Where a page and the law in
  `docs/specs/wetten-overheid/` differ, the law governs and the difference
  is an issue to raise.

## Pages

- `pages/copyright.html` sha256 `8f1e993d7ca1235931b3b58c3dda00a0a77ccb0bf4f4512db742042b4299b0be`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/niet_in_enig_menu/prive/copyright>
- `pages/sv-index.html` sha256 `f9fb00d13f4286ddd330b0bb73cf182eec8ec199201f37042eb067369f06aa4f`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/stichtingen_en_verenigingen>
- `pages/sv-belastingplicht.html` sha256 `e1ab2aef92608795a15e586e31c5eebe2cfda9e3e0a3f947743ca6fd7270a4a1`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/belastingplicht/>
- `pages/sv-omzet-en-btw.html` sha256 `0e1b6321ce19194ca01444e699ab7dfa875e51ddf09e8c9ba1fcf42e6e4e62c1`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/omzet-en-btw/>
- `pages/sv-winst-en-vpb.html` sha256 `3c94601632d11e40c8fb6560b32374a72669db2fddeb084b56b60dfdc4486ee8`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/winst-en-vennootschapsbelasting/>
- `pages/sv-vrijwilligers.html` sha256 `ad8e39c06790b94d86a05daf5780c6df08aec566a39357f4f0e3652035213de8`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/>
- `pages/sv-vrijwilligersregeling.html` sha256 `c7dabca73c079ad8e957e2c38c7ccb4419acf7a9961cd7b468139717bbbff539`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling>
- `pages/sv-vrijwilligersregeling-2024.html` sha256 `b1ff93d01393acaee44cdf38cc1fdc41738b4f5031bd3a10996cf1e79971763b`
  <https://web.archive.org/web/20240714052950id_/https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling>
- `pages/sv-vrijwilligersregeling-2025.html` sha256 `ab0eaf455678839e8ef433cdd525f4ce431c0ee085d8119e110b98d367de823d`
  <https://web.archive.org/web/20250514182842id_/https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling>
- `pages/sv-giften.html` sha256 `5023bbf7b99a28c2653c6357b677baae8b942ad8471829a34305e908053c45b8`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/giften-en-erfenissen/>
- `pages/sv-als-er-iets-verandert.html` sha256 `83bdfe66c674653106837d2b5de01aa19f630befe664358c298c5238ba93510d`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/als-er-iets-verandert/>
- `pages/sv-check.html` sha256 `afd59ef418770d2314832bb79f0235f5a3f31dc396c1e4aa398a2d692980f1ce`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/hulpmiddel-check-voor-stichtingen-en-verenigingen>
- `pages/vpb-belastingplicht.html` sha256 `85ee3422217cfb9b38d33ea40bf03af9542e84224814d8f8fb173bd9f226f328`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/>
- `pages/vpb-sv-wanneer-aangifte.html` sha256 `aa78a2fa8a7a5577626448a167e6a49dc6828ac88686292a0b327cda605ac6e4`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/wanneer_aangifte_vpb_doen>
- `pages/vpb-sv-vrijstelling.html` sha256 `5e5f87248288377f7fa0df2c21d89a6f04ac46152e0c0130b71678339d449047`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/vrijstelling>
- `pages/btw-berekenen.html` sha256 `becc039c135c62591756a0325dee9fd99057df803c324aca9006f445fe8c4fd2`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_berekenen_aan_uw_klanten/btw_berekenen_aan_uw_klanten>
- `pages/btw-tarief-diensten-9.html` sha256 `bd8a48347b9cff92a83634251046f8379213160868f84cf6168463109ccdf9c1`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/diensten_9_btw/diensten_met_9_btw>
- `pages/btw-tarief-goederen-9.html` sha256 `badad58a43a5cc7ab1ca33391c8bb2cc2641b5ea141682c0b174acf2b0bd9091`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/goederen_9_btw/goederen_met_9_btw>
- `pages/btw-vrijstellingen.html` sha256 `612a8bfe0a355c6e567e79944900d15c00eb9d2505a31039017a9d73a30c57ad`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstellingen>
- `pages/btw-vrijstelling-sport.html` sha256 `56a3c4cdfb8fcfa3a2bd56db768b65a036a6feb48760cdc705279841c800fa34`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sportorganisaties/vrijstelling_voor_sportorganisaties_en_sportclubs>
- `pages/btw-vrijstelling-fondsenwerving.html` sha256 `af267fe863cd671abaf606fc0a39d1882d88532fdc1d1aa1d00fb1d3a8d32a44`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/fondsenwervende_activiteiten/vrijstelling_voor_fondsenwervende_activiteiten>
- `pages/btw-vrijstelling-kantines.html` sha256 `21ffb0e6021da189b71ea956141d35a640aed3d5f84c1b862b5e1df4cc532d0e`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_levering_eten_en_drinken_in_kantines_van_verenigingen_scholen_en_instellingen>
- `pages/btw-vrijstelling-sociaal-cultureel.html` sha256 `da04bde77aba5aa898ab24b02117bef415a2ba4597cd9d539414065d07241116`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sociaal_culturele_instellingen/vrijstelling_voor_sociaal_culturele_instellingen>
- `pages/btw-vrijstelling-kansspelen.html` sha256 `69a40d147819f3609062f826a1e946eb72de01b9dacf52ea63df8288dccfdbc3`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_kansspelen>
- `pages/btw-kor.html` sha256 `18b4ff6729ac02667ece471b51735e9afba07dda0437514dd2d1115336e647d7`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/kleineondernemersregeling>
- `pages/btw-kor-voorwaarden.html` sha256 `2b0b558b28b800ed09464a39125ebc2df1b5bb453f25ee8035f33f4846b155e0`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/kor-voorwaarden>
- `pages/btw-kor-meedoen.html` sha256 `46ef940a5e92726ec0b2c0b3695857599f0b72431c15bf4903e7bc01b100396e`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling>
- `pages/btw-aangiftetijdvak.html` sha256 `9a4b3b360f16edc6754ab6f6c94205c5b4f01ff65bbe1c4ae0a3748609c24113`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/wijziging-aangiftetijdvak-btw>
- `pages/btw-altijd-aangifte.html` sha256 `89d91636478650e2cd4e5324b244f230fb59bad33e9d983584da9605c98bc309`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/moet-ik-altijd-btw-aangifte-doen>
- `pages/btw-aangifte-invullen.html` sha256 `f4fc58ce8ce9a0a8925ab39d75b7e343a6bc0799dfb6236f817dd2fb987c5808`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/ik-moet-btw-aangifte-doen-hoe-vul-ik-die-in>
- `pages/btw-uiterste-data.html` sha256 `908fd0ef063741cf941dd68d6f0c4c2b30b0e3c6c7b71778e03074f82700ca73`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/uiterste-aangifte-en-betaaldatums>
- `pages/btw-id.html` sha256 `7f08510e7d89711e1ef6d1e41468c619ce013ec3ca0d566a361522b9a22ae10e`
  <https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/btw-identificatienummer-en-omzetbelastingnummer>
- `pages/btw-aftrek-belast-vrijgesteld.html` sha256 `82b86be39d514214cc84f5718d2fc09e2876fd200729638d6c67d53ba8860c2b`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/belaste_en_vrijgestelde_omzet/>
- `pages/btw-aftrek-bepalen.html` sha256 `aa9c5206bed387485cea162b77a4c959b2fb664160130286a4b27c4fbecb3c2a`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/belaste_en_vrijgestelde_omzet/inschatting_van_het_gebruik2/inschatting_van_het_gebruik>
- `pages/btw-herziening-niet-investering.html` sha256 `48c71f7e1838d2da9bbeedd56187a7d2f4f2da69cc15ddcbbb14a77c72188db4`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/belaste_en_vrijgestelde_omzet/inschatting_van_het_gebruik2/herziening_aftrek_niet_investeringsgoederen_en_diensten>
- `pages/btw-vrijgesteld-leveren.html` sha256 `e8e3f241615f5ff19e7d500bd3dda2dbedb959c8a15723d7dc9ec95764c3ee9e`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/wat_moet_u_doen_als_u_vrijgestelde_goederen_of_diensten_levert>
- `pages/btw-aangifte-corrigeren.html` sha256 `a8bc36a05082119992f80701055ae9f473b53abe7210041f5dadccc907709b10`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aangifte_doen_en_betalen/aangifte_corrigeren/>
- `pages/administratie-bewaren.html` sha256 `8ef5505ac4c63ed8d3cc5e7ea6e301b7f5b37a953af8e7d6eae0741377502d95`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/hoelang-moet-u-gegevens-bewaren>
- `pages/administratie-opzetten.html` sha256 `4c5784b0df4044ff022def0c9e3d796357386804c92d497cffee1beaf8fc33c9`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/een_administratie_opzetten>
- `pages/anbi-voorwaarden.html` sha256 `f2c7d5a1daf45cb9060fac505359b1e48800b2dbcd4c9103c461a47e51e14077`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/goede_doelen/algemeen_nut_beogende_instellingen/aan_welke_voorwaarden_moet_een_anbi_voldoen/>
- `pages/sv-copyright.html` sha256 `59145b218d6dd970771d24cd32718d45f037fa17982ef1810e19818f748cf3b7`
  <https://stichtingenvereniging.belastingdienst.nl/copyright/>
- `pages/sv-aftrek-voorbelasting.html` sha256 `67c3c2b7f72d2d841fd706d01d377f5f8d8fb88d33b6fa4c8751a87f77c12fdb`
  <https://stichtingenvereniging.belastingdienst.nl/aangifte/aangifte-omzetbelasting/aftrek-voorbelasting/>
- `pages/sv-invullen-rubrieken.html` sha256 `d174f00305f471b381c6348fb01896fabcfe8462f6c420c1e6a1177289c2a491`
  <https://stichtingenvereniging.belastingdienst.nl/aangifte/aangifte-omzetbelasting/invullen-rubrieken/>
- `pages/btw-verlegde-btw-aftrekken.html` sha256 `2e7c5a728efeb368df7a382c39f9d6b0721a85d6e4055e9ff500afa7bc718476`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/welke_btw_is_aftrekbaar/verlegde_btw_aftrekken>
- `pages/btw-aangifte-eu-afnemen.html` sha256 `09aab7aa1f648c03fa140689b31c056cf76527bf5af6bf4b9fd86e4c49b35763`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/zakendoen_met_het_buitenland/goederen_en_diensten_afnemen_uit_andere_eu_landen/aangifte_doen/aangifte-doen-van-goederen-en-diensten-uit-andere-eu-landen>
- `pages/btw-aangifte-niet-eu-diensten.html` sha256 `6c1d02900b302ff7651647f02448aeafaa7a26a551461a1ac03da8b11ca3b3e4`
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/zakendoen_met_het_buitenland/zakendoen_buiten_de_eu/aangifte_doen_als_u_zakendoet_buiten_de_eu/aangifte_doen_als_u_diensten_afneemt_van_leveranciers_uit_niet_eu_landen>
- `pages/odb-copyright.html` sha256 `f6e0647dfb991085d12631ded3bdd23d25ccd5b5045b7a082ec6ddb808ec8e18`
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
- Package XMLAuditfile-Financieel-XAF-v-4.0.3: `https://odb.belastingdienst.nl/wp-content/uploads/2025/04/XMLAuditfile-Financieel-XAF-v-4.0.3.zip` sha256 `49ba39862d10277130b170002933bfdfe804b33c145a5b4f975341c7578c9f1c` (1127379 bytes; cached as `.vendor-cache/belastingdienst/XMLAuditfile-Financieel-XAF-v-4.0.3.zip`)
- Members digest XMLAuditfile-Financieel-XAF-v-4.0.3: `c3b91da146b3d878bca5a0ebdf8e389c34097971b52a315c361a4172884045fa` (2 of its 8 files committed;
  the PDFs, nested ZIPs and filing-only members stay cache only)

## Refresh

1. Pages: re-run the script; a changed page fails with its name. Read the
   change against `docs/rules-as-code.md`, update its sha256 in the script
   and the tree digest of the "Belastingdienst guidance pages" row.
2. ODB: read <https://odb.belastingdienst.nl/documentatie/> for a new
   version (vNN) of a pinned stream or the next tax year's stream, and add
   or move its `Belastingdienst ODB ...` row to the ZIP URL and sha256.
3. Run `scripts/vendor/belastingdienst.sh` and `scripts/checks/versions.sh`.
