#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/cached-pages.sh
#
# Fetches the web pages and documents the design cites whose terms grant no
# reuse, or state none, into the git-ignored .vendor-cache/<tree>/, CACHE
# ONLY. Each tree commits only docs/specs/<tree>/PROVENANCE.md:
#
#   fido-ctap              FIDO Client to Authenticator Protocol 2.2
#   privacy-guidance       the AP DPIA list, WP248 rev.01, EDPB 07/2020
#   congressus-kennisbank  the Congressus help articles docs/ARCHITECTURE.md
#                          cites by number
#   processor-terms        the processing terms of Hetzner, Sentry and
#                          Google that the verwerkersovereenkomst rests on
#   case-law               the judgments docs/ARCHITECTURE.md cites
#   signature-sources      the ETSI standards on PAdES, signature validation,
#                          QC statements and trusted lists, and the KvK and
#                          Logius pages the KvK extract check rests on
#   ponto-connect          the Ponto Connect v2 services, API reference,
#                          webhook and security pages of the Isabel API Hub,
#                          and Ponto's terms v5.0 and Connect integration page
#   peppol-network         the OpenPeppol agreement, regulations and Dutch
#                          authority requirements, and the peppol.nl and NPa
#                          pages on joining Peppol
#   peppol-providers       the API, terms and pricing pages of the Peppol
#                          service providers docs/research/peppol-providers.md
#                          compares
#   retention-guidance     the Belastingdienst brochure on the fiscal
#                          bewaarplicht, the Ondernemersplein page on
#                          invoices and the Nationaal Archief's preferred
#                          formats, behind docs/research/document-storage.md
#   switching-packages     the help pages of the packages a vereniging moves
#                          from, on their auditfile export
#
# Every file is pinned below by URL and sha256, and each tree by the digest
# its row of docs/VERSIONS.md records. These sites put a fresh nonce or
# Cloudflare token in every response and shuffle attributes in their
# markup, so the pin of an HTML page hashes its text: scripts, styles,
# comments and tags removed, a <time> reduced to its datetime, whitespace
# collapsed (text_of). A page whose line names an element, such as main or
# article, hashes only the text of its first such element, so a change to the
# site's navigation or footer keeps the pin. A PDF or XML file is pinned on
# its bytes. The cache holds every file as served.
#
# Usage:
#   scripts/vendor/cached-pages.sh          fetch every tree and stamp
#   scripts/vendor/cached-pages.sh --check  fetch nothing; check each
#                                           PROVENANCE.md against its row,
#                                           that no copy is committed, and
#                                           each cache (when present)
#   scripts/vendor/cached-pages.sh --self-test
#                                           check the pin rule on synthetic
#                                           pages, offline
#
# Requires: curl, shasum, awk, perl.
#
# No specification governs this file: our own design (the cache mode of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

trees=(fido-ctap privacy-guidance congressus-kennisbank processor-terms case-law signature-sources ponto-connect peppol-network peppol-providers retention-guidance switching-packages)

# The docs/VERSIONS.md row that pins tree $1.
row_of() {
  case "$1" in
    fido-ctap) echo "FIDO CTAP 2.2 document" ;;
    privacy-guidance) echo "Privacy guidance documents" ;;
    congressus-kennisbank) echo "Congressus kennisbank articles" ;;
    processor-terms) echo "Processor terms" ;;
    case-law) echo "Case law documents" ;;
    signature-sources) echo "Signature sources" ;;
    ponto-connect) echo "Ponto Connect documentation" ;;
    peppol-network) echo "Peppol network sources" ;;
    peppol-providers) echo "Peppol service provider documentation" ;;
    retention-guidance) echo "Retention guidance documents" ;;
    switching-packages) echo "Switching packages help pages" ;;
    *) die "no tree $1" ;;
  esac
}

# One line per file: `tree path sha256 url [element]`.
file_list() {
  cat << 'FILES'
fido-ctap fido-client-to-authenticator-protocol-v2.2-ps-20250714.html a2b6fa12ca870097aad2e396200ec507825fed67b7e3ed6ea70537ab9a14bb79 https://fidoalliance.org/specs/fido-v2.2-ps-20250714/fido-client-to-authenticator-protocol-v2.2-ps-20250714.html
privacy-guidance ap/stcrt-2019-64418.xml fad0fa73d3ecf05624e835aa873838b53a6435f0bac63f3f4083999271eea482 https://zoek.officielebekendmakingen.nl/stcrt-2019-64418.xml
privacy-guidance ap/stcrt-2019-64418.pdf 7003538e9c53589ca1a1443edc2de98e4d31c70effa5212a6dfbcdc515928c4b https://zoek.officielebekendmakingen.nl/stcrt-2019-64418.pdf
privacy-guidance article29/wp248rev.01.pdf 4de1ee2df6bbe9517847b45ba8b0657e7de4c1bd796f107d940df255ca6ded67 https://ec.europa.eu/newsroom/article29/redirection/document/47711
privacy-guidance edpb/EDPB_guidelines_202007_controllerprocessor_final_en.pdf f47d0428ebfab4e4767495bd87e11cbd370439105f35baf710fe9fb31a043e22 https://www.edpb.europa.eu/system/files/2023-10/EDPB_guidelines_202007_controllerprocessor_final_en.pdf
congressus-kennisbank 1163422.html 18ab1abda559744af45b8dcb276bf80f9bbd0644e2b38e87463d3cdf9304ba15 https://support.congressus.nl/nl/articles/1163422-authenticatie-in-twee-stappen-instellen
congressus-kennisbank 1770842.html 2c9583f05fa5e524ae4c1fd2bb381b8a93fb79e0e8c1f3d5123a854ffa0901dc https://support.congressus.nl/nl/articles/1770842-gebruikers-en-gebruikersgroepen
congressus-kennisbank 1770865.html 0ef5c40d99b0ea8a2e97209185883909e298cc3fe6aac5cdf23d68174d46c00e https://support.congressus.nl/nl/articles/1770865-rechten-van-gebruikersgroepen
congressus-kennisbank 2579854.html 2f7fa90576bc9d5476629d92392fa6604e4aeba915903f4fc30f4feb06d0344c https://support.congressus.nl/nl/articles/2579854-introductie-inloggen-met-congressus-oauth2-en-openid-connect
congressus-kennisbank 2579968.html 2ebf84cde611f4082ab41b2d603460b8da33de89b3b8cb33493e5487a5609776 https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen
congressus-kennisbank 2637210.html 99d51913d457668ef7abb3dd9275bd1999b3796e89995d9083eca0ff75f4f3b1 https://support.congressus.nl/nl/articles/2637210-welke-scopes-zijn-er-beschikbaar
congressus-kennisbank 2743284.html 68915ef3d04005680c0c0af4ebe5d3c4f33b0377702691a42f34ca0ec000258d https://support.congressus.nl/nl/articles/2743284-hoe-verloopt-inloggen-met-congressus
congressus-kennisbank 2781235.html e40e15f7ef616d9e8bc97788d00736d4d863dd6473f1198070467377ecd1a05c https://support.congressus.nl/nl/articles/2781235-introductie-congressus-api
congressus-kennisbank 2781242.html 3e95eb44ab0a75dd579f960a643dc61ddbfeae9f5f5c5f0585397b85b4ed651d https://support.congressus.nl/nl/articles/2781242-toegang-tot-de-congressus-api
congressus-kennisbank 2781282.html a4312e7ab742a931b664fbe3e83e58a6a350f5017ca0bdffa9e7b4b1022aa0d0 https://support.congressus.nl/nl/articles/2781282-api-documentatie
congressus-kennisbank 2781292.html 20e88e3f9b0714e744563a02eff64ad156819a2a82bd802a5f18398d902ed6cb https://support.congressus.nl/nl/articles/2781292-wat-is-het-verschil-tussen-de-congressus-api-en-inloggen-met-congressus-oauth2-en-openid-connect
congressus-kennisbank 4449174.html 9bbd0c29e63aa6c7349188b8c96bdc875d9eb2f839d53342cd82c41b96940621 https://support.congressus.nl/nl/articles/4449174-sepa-machtiging-toevoegen-en-of-iban-met-incasso-machtiging-wijzigen
congressus-kennisbank 4860333.html 4a264dc7991453db0181077643ec0bf14256bd7f1a728cc248e0ccaee272d291 https://support.congressus.nl/nl/articles/4860333-een-creditfactuur-maken
congressus-kennisbank 6087302.html 2439a3060246f4b0ec6f3250264b51c31782f9ca525c628b17679037f0feaa66 https://support.congressus.nl/nl/articles/6087302-je-mollie-account-koppelen-aan-congressus
congressus-kennisbank 9665410.html 7e03ec115029d9d71d64b51e3dc1aee63a83d4e83a7c980be291b2b33c1becf8 https://support.congressus.nl/nl/articles/9665410-betalingen-ontvangen-en-verwerken
congressus-kennisbank 18356268.html 89d39ef841cb8fb87ac992243b0ed75c35f92ef6f64ae417bfee662e40ebe9d8 https://support.congressus.nl/nl/articles/18356268-inloggen-met-congressus-via-openid-connect
congressus-kennisbank 18930796.html 870351f36dbe53094f1939b096e519abe9884abc1d87642a9ea891c214ad1b4e https://support.congressus.nl/nl/articles/18930796-webhooks
congressus-kennisbank discovery/www.histos.nl.json 2b15abaf1c2c991e41d45a78016a84f01042686bd5c15a5eef124c397cdee539 https://www.histos.nl/.well-known/openid-configuration
processor-terms hetzner/DPA_en.pdf c296623216f708fbd59a3adbcb2064618d9acc6953fa52750ae09a65f1999b13 https://www.hetzner.com/AV/DPA_en.pdf
processor-terms hetzner/TOM_en.pdf 909c29526f544131bf6c3bb4a9dbba084ab091adfb4783c420fba5b483e50d0b https://www.hetzner.com/AV/TOM_en.pdf
processor-terms hetzner/subcontractors.pdf c9b57ad50cd2bbb1d9023247b3462c0a43aed0c2d02d50090aa1b38f18a2f81c https://www.hetzner.com/AV/subcontractors.pdf
processor-terms hetzner/data-protection-at-hetzner.html b1bf68d5a3bbca0099a8f603ca6adf3ec10be7a5c1f1bde3f7166aee3a5aaa67 https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner/ article
processor-terms hetzner/cloud-servers-faq.html 2d549dd3d60434a45aeb495475b1a2182018e3aa8d5accd403899372296c10be https://docs.hetzner.com/cloud/servers/faq/ article
processor-terms sentry/dpa.html 1e7f952a1086fef02d2b51921559cefea551a361c56c304a98f0b0f4b82dfc0b https://sentry.io/legal/dpa/ main
processor-terms sentry/subprocessors.html de527fa511ead0fc5b1dabb1bcace34b14a39fcafa7514ed0bb6e19e36625303 https://sentry.io/legal/subprocessors/ main
processor-terms sentry/data-storage-location.html 24dc8323f63827c36c7f35e26fdffee920399231b4f39d405d12d50f5ea28ced https://docs.sentry.io/organization/data-storage-location/ main
processor-terms google/data-processing-addendum.html 6ee5be970ba9879b71b28dcfeed927651b40fc1992f9dd97ceabcae5d8f734a5 https://cloud.google.com/terms/data-processing-addendum/ article
processor-terms google/choose-a-geographic-location-for-your-data.html 93f5e077cdeee06c3692bda46dd4fce250c802e531d202d02845ee9316ae9563 https://knowledge.workspace.google.com/admin/compliance/choose-a-geographic-location-for-your-data article
processor-terms google/route-outgoing-smtp-relay-messages-through-google.html 580c1db6e3f92a1f3ef48044a15597e8a257d40aed3089d1dead0edddc3dc9d9 https://knowledge.workspace.google.com/admin/gmail/advanced/route-outgoing-smtp-relay-messages-through-google article
processor-terms google/google-entity.html 59d2142de670a109d52ccb043c061894133d8e562a4271dff2eb54c61fc3419e https://cloud.google.com/terms/google-entity
case-law rechtspraak/ECLI_NL_RBOVE_2017_417.xml c267f6dfc00ad365587ff86ec874cdef1b4ef904405f03eea5e0a64373966bca https://data.rechtspraak.nl/uitspraken/content?id=ECLI:NL:RBOVE:2017:417
case-law curia/62020CJ0037.nl.xhtml d34a7e593912f2d513101967c1fd1374705329a9314f568b99c2f0dd3b468f34 https://publications.europa.eu/resource/cellar/a0a0b6de-6a48-11ed-b14f-01aa75ed71a1.0020.05/DOC_1
case-law curia/62020CJ0184.nl.xhtml 47a046b9c8a94a77930338a3c235688ec20377823f1626690c9cb2472274c43e https://publications.europa.eu/resource/cellar/73030d0a-117c-11ed-8fa0-01aa75ed71a1.0018.05/DOC_1
case-law curia/62021CJ0252.nl.xhtml 8c921c395dff9e486884be5024107d98aa4d0ff16c57e8607981cb1cc80a61c5 https://publications.europa.eu/resource/cellar/8e2539fb-1a3f-11ee-806b-01aa75ed71a1.0020.05/DOC_1
signature-sources etsi/en_31914201v010201p.pdf 93e01407673ae22bdd0fadfc3a85df76411f1cfb1a3b53db47326a9d9658efb3 https://www.etsi.org/deliver/etsi_en/319100_319199/31914201/01.02.01_60/en_31914201v010201p.pdf
signature-sources etsi/en_31914201v010301p.pdf 10c8ee4bd975013fa7d9a1434f56e48e7f2fe847472f0557704e633ff74d4b4c https://www.etsi.org/deliver/etsi_en/319100_319199/31914201/01.03.01_60/en_31914201v010301p.pdf
signature-sources etsi/en_31910201v010401p.pdf 11168f0059997cb58915c83ec1347fc66fdbabcd827e5ca7c23ecaf3cf457b3d https://www.etsi.org/deliver/etsi_en/319100_319199/31910201/01.04.01_60/en_31910201v010401p.pdf
signature-sources etsi/en_31941205v020401p.pdf 5ce35043d969b42eae8515b265a05fa94874e4251bf99a8586cd70422c527678 https://www.etsi.org/deliver/etsi_en/319400_319499/31941205/02.04.01_60/en_31941205v020401p.pdf
signature-sources etsi/ts_119612v020401p.pdf 83285a1069e369d225cf16a0051a46b1f9d8961b6ad5d66bb7650351309a5196 https://www.etsi.org/deliver/etsi_ts/119600_119699/119612/02.04.01_60/ts_119612v020401p.pdf
signature-sources kvk/uittreksel-handelsregister.html 98b6490ed898ffea401c8afcc0658277fa236e17c347ba8d74e963803e7bd4b2 https://www.kvk.nl/producten-bestellen/uittreksel-handelsregister-kamer-van-koophandel/ main
signature-sources kvk/digitaal-gewaarmerkte-documenten.html 0e37b18ce49c625e6ae80aa1eae138316ca88806af543c13324e623e5b7a5cef https://www.kvk.nl/producten-bestellen/digitaal-gewaarmerkte-documenten/ main
signature-sources logius/pkioverheid.html 65c1c4f0fc88465631996e21bdc012d70195f649e9de2ea70df51bdef70babae https://www.logius.nl/onze-dienstverlening/toegang/pkioverheid main
ponto-connect isabel/index-D8sfIHga.js 9aacec4a76c64d0b367c4601c18fe55d9921930a78b5165faede1c78260c864b https://documentation.isabel.eu/assets/index-D8sfIHga.js
ponto-connect isabel/Products-BH4OcaSQ.js ab91c852024111433bd5a376521c2151a88b0719aab588e8b9c37c6440429501 https://documentation.isabel.eu/assets/Products-BH4OcaSQ.js
ponto-connect isabel/GettingStarted-C4H5761C.js bc14d276002856865c6dc5df172cbcddd0cc77bde5a3f1ed04dbc3324c0c5a61 https://documentation.isabel.eu/assets/GettingStarted-C4H5761C.js
ponto-connect isabel/GoLive-D-bDRdKt.js ac11ca51f106fcdde40f73a5a072391eba64660ebdf035d4af7b2d6a805486c1 https://documentation.isabel.eu/assets/GoLive-D-bDRdKt.js
ponto-connect isabel/FAQ-C6mX19Ue.js fc7a5c39cc66177c380dc1095d22f8e18cd94ab805ea2fdec13491d79955c590 https://documentation.isabel.eu/assets/FAQ-C6mX19Ue.js
ponto-connect isabel/Changelog-DrxlQqPs.js 4d8d27988bf96ae75b734cc1b3615129eeed386fd56bfd4d300778dd96653975 https://documentation.isabel.eu/assets/Changelog-DrxlQqPs.js
ponto-connect isabel/Api-UPMVYewd.js 4a2884c5f23f7e36abdeaebf278495ae4a2411b0e08a1ecadc6d6ed233f9a993 https://documentation.isabel.eu/assets/Api-UPMVYewd.js
ponto-connect isabel/TheSynchronizationSection-DsetecCy.js 307a44381a3c363f2f45c176674eb3d914f25ab7ac5e75d4c14ee2e0c1caf093 https://documentation.isabel.eu/assets/TheSynchronizationSection-DsetecCy.js
ponto-connect isabel/Webhooks-BMM68kLm.js 3141e98e67bc7e3247ca49f5e6d31d8c9ea1da30784fc29c482ea60c98257257 https://documentation.isabel.eu/assets/Webhooks-BMM68kLm.js
ponto-connect isabel/Api-BObjXPDH.js 41f7517c6b305da1d69ca6532612035a8b7582a8c7481aa01c4a80f74b3ee2f5 https://documentation.isabel.eu/assets/Api-BObjXPDH.js
ponto-connect isabel/Security-D_kZko2I.js ad9d5d81291f1d660995a505a8362daa7caba093904d8040aa54babd2814a9d9 https://documentation.isabel.eu/assets/Security-D_kZko2I.js
ponto-connect myponto/v5.0-VoYkJZie.js 2f89a9e44a147a234d9d2338c924c8691be62d22e418390ebb76f6d9711afa2b https://documentation.myponto.com/assets/v5.0-VoYkJZie.js
ponto-connect myponto/ConnectIntegrations-DDNiipaZ.js 16173df08a720592ebae9bc743bf7f1f871892b0d83d69efd29e565a2d7145c8 https://documentation.myponto.com/assets/ConnectIntegrations-DDNiipaZ.js
peppol-network openpeppol/nl-pasr.pdf 171be1ea7533754ae6f7827a4e961678317e84295d1b35f277a17c3210972d4b https://openpeppol.atlassian.net/wiki/rest/api/content/2889318401/child/attachment/att4056416259/download
peppol-network openpeppol/service-provider-agreement-4.0.2.pdf ebfa9e7269899d69426d77fbce3876f68ce92f9f92b6843f1d70509c4ea8af2e https://openpeppol.atlassian.net/wiki/rest/api/content/2889089036/child/attachment/att4362731521/download
peppol-network openpeppol/internal-regulations-part-ii-5.0.0.pdf e3d5c4784fab040b20e6fe6c8bdaedf45d713b0b6d8c292b318b6481a0f8a31b https://openpeppol.atlassian.net/wiki/rest/api/content/3963191334/child/attachment/att5764382735/download
peppol-network peppol-nl/aansluiten-op-peppol-als-softwareleverancier.html e9785c937d3f196f6fe3e7fb7b274d9cbb9a33772ecb1c4138639841dd191429 https://www.peppol.nl/nl/aansluiten-op-peppol-als-softwareleverancier main
peppol-network peppol-nl/aansluiten-op-peppol-een-serviceprovider.html 3b08787fbe149b0f97c96b389353d070b65e8133f57900d026aaf289c270a149 https://www.peppol.nl/nl/aansluiten-op-peppol-een-serviceprovider main
peppol-network peppol-nl/kabinet-kiest-voor-verplichte-e-facturatie-tussen-bedrijven-vanaf-2030.html a52b31e8717896fa82ddccfce9da4b41f1d0d8023cf91c8e7425b8e7195b26d4 https://www.peppol.nl/nl/nieuws/kabinet-kiest-voor-verplichte-e-facturatie-tussen-bedrijven-vanaf-2030 main
peppol-network npa/aanmelden-als-serviceprovider.html 8d3cb22be56960617fbf9d3d9333b69d5b508c26332aac954d45f8b4ecdb28bf https://www.peppolautoriteit.nl/aanmelden-als-serviceprovider main
peppol-providers recommand/docs-oauth.html 2fe178d34427a50346002fa251fbc33d9be42323045aaa9097a6aac9c53779d4 https://docs.recommand.eu/docs/oauth main
peppol-providers recommand/docs-receiving-documents.html bba902ed95f0980b3459b6ae1344867b6ec7af81e998b87366ae891e5808b6e2 https://docs.recommand.eu/docs/receiving-documents main
peppol-providers recommand/docs-working-with-webhooks.html 4d84f5a66d67328f9ec810980c363446cd4ef9691b2f87b53beb79ef8fd3eb76 https://docs.recommand.eu/docs/working-with-webhooks main
peppol-providers recommand/countries-netherlands.html 5654ec00b4481aa59ae1a348e60143eea70fa4fb5c831571bd3360eb70c6b53a https://recommand.eu/en/countries/netherlands main
peppol-providers recommand/legal-dpa.html 6d0a45a3ac0a2b3036936bc0181572b2803bcdcb14c85a80c728fd3754ffe6f9 https://recommand.eu/en/legal/dpa main
peppol-providers recommand/legal-subprocessors.html 18be130f216474912e67698142e66a042afc7c66b0e9e158c2770c7e214369df https://recommand.eu/en/legal/subprocessors main
peppol-providers recommand/security.html 92b2b986b0a9235c28026274503ef02597af47e6644e39201578d24e7281dbb1 https://recommand.eu/en/security main
peppol-providers recommand/pricing.html c6c5c2bff80c074c5392abdd0ca0a984208ef930b0d24dc80f72027fac171f0c https://recommand.eu/en/pricing main
peppol-providers billit/docs-oauth-faq.html c5d2dc6726dacb6478a6dae9190323d8456697b1bc4ce883cb809a99e675f2fb https://docs.billit.be/docs/oauth-faq main
peppol-providers billit/reference-peppol-getinbox.html af3cc8dfa7b01473b7283b3babae5bba48fdd02ca4db9f3c3696e242c6eb2ecd https://docs.billit.be/reference/peppol_getinbox-1
peppol-providers billit/prijzen-nl.html d7312921fbf295379f18f7ad5544fd90cb9456db6031c6fca2731c37c6f20788 https://www.billit.eu/nl-nl/prijzen/
peppol-providers billit/sub-processors-billit-nv.html 94d76cee971d66e8b2c2ab7a12fdc0f71772f574c3fe9c8a88a87b7d40da441d https://www.billit.eu/en-int/legal-info/sub-processors/sub-processors-billit-nv/
peppol-providers b2brouter/docs-introduction.html f84011957cd9dcd64f8380ebf6897013ac95e69b657b1e208e1781f5cdcbd20b https://docs.b2brouter.net/en/developers/start-using-our-api/introduction main
peppol-providers b2brouter/prijzen.html b665f25f45c3d073c93f5378c92f220ee328345713817db8310ab0c29c3fd1c2 https://www.b2brouter.net/be/nl/prijzen/ main
peppol-providers econnect/prijzen.html 88a7330b5aed3b0806d9b04e87e01ea9112a321bbb78f7f6bc1b767c0ea3b680 https://econnect.eu/nl/prijzen main
peppol-providers econnect/docs-getting-started.html e4505f402bea1b586577331f8a831614f88ff0a362c5e0108155f8a2e7a27427 https://econnect.eu/en/docs/developers/getting-started
retention-guidance belastingdienst/geautomatiseerde_administratie_en_fiscale_bewaarplicht_al0401z14fd.pdf 7e1e494d3c835bb336c0ff3a9d5246f2e4437a13d9a88890d1ab24f54edc98ff https://download.belastingdienst.nl/belastingdienst/docs/geautomatiseerde_administratie_en_fiscale_bewaarplicht_al0401z14fd.pdf
retention-guidance ondernemersplein/facturen-maken-en-versturen.html ee1c856adb465a85c810c71ad5134b0f04db6ee75ee51150dfffa4d0b659a43c https://ondernemersplein.overheid.nl/wetten-en-regels/facturen-maken-en-versturen/ main
retention-guidance nationaal-archief/preferred-and-acceptable-formats.pdf 889846e6486658aed786b541050dafc146a818b69b39e5c7515560a49b28d165 https://www.nationaalarchief.nl/sites/default/files/field-file/National%20Archives%20of%20the%20Netherlands%20preferred%20and%20acceptable%20formats.pdf
switching-packages e-boekhouden/auditfile.html b74452da3a442c77ea541286a299d7142fd60edf13fce36b10f6c4bd3a91b04a https://www.e-boekhouden.nl/boekhoudtermen/auditfile
FILES
}

# The text of the HTML page $1, the part of it that stays the same between
# two fetches: the whole page, or with an element name $2 only its first such
# element, and a page without one fails. A <time> element becomes its
# datetime attribute, because its text can be relative ("Meer dan 3 weken
# geleden bijgewerkt") and changes with the day of the fetch.
text_of() {
  ELEMENT="${2:-}" perl -0777 -pe '
    my $element = $ENV{ELEMENT};
    if ($element ne "") {
      m/(<\Q$element\E\b.*?<\/\Q$element\E\s*>)/is or die "no <$element> element in $ARGV\n";
      $_ = $1;
    }
    s/<(script|style|noscript)\b.*?<\/\1\s*>//gis; s/<!--.*?-->//gs; s/<time\b[^>]*?\bdatetime="([^"]*)"[^>]*>.*?<\/time\s*>/ $1 /gis; s/<[^>]*>/ /gs; s/\s+/ /g' "$1"
}

# The pin of file $1: the sha256 of its text for an HTML page, of the text of
# its element $2 when one is named, of its bytes otherwise.
pin_of() {
  local text
  case "$1" in
    *.html)
      text="$(text_of "$1" "${2:-}")" || exit 1
      printf '%s' "$text" | shasum -a 256 | cut -d' ' -f1
      ;;
    *) corpus_sha256 "$1" ;;
  esac
}

# The element whose text pins file $2 of tree $1, if its line names one.
element_of() {
  file_list | awk -v tree="$1" -v path="$2" '$1 == tree && $2 == path { print $5 }'
}

# The digest of the cache tree $2 held in the folder $1: corpus_tree_digest
# over the pins, so it holds as long as every file keeps its pin.
pins_digest() {
  local dir="$1" tree="$2" path
  (
    cd "$dir" || exit 1
    find . -type f -print0 | LC_ALL=C sort -z |
      while IFS= read -r -d '' path; do
        printf '%s  %s\n' "$(pin_of "$path" "$(element_of "$tree" "${path#./}")")" "$path"
      done | shasum -a 256 | cut -d' ' -f1
  )
}

check() {
  local tree dest want recorded stray
  for tree in "${trees[@]}"; do
    dest="docs/specs/$tree"
    corpus_check_provenance "$dest"
    want="$(corpus_pin_sha256 "$(corpus_pin_cell "$(row_of "$tree")")")"
    corpus_check_pin "$dest/PROVENANCE.md" Mode "cache"
    recorded="$(corpus_provenance_digest "$dest/PROVENANCE.md" "Cache tree digest")"
    [[ "$recorded" = "$want" ]] ||
      corpus_fail "$dest/PROVENANCE.md records cache tree digest '${recorded:-nothing}', $corpus_matrix pins $want"
    stray="$(find "$dest" -mindepth 1 ! -name PROVENANCE.md | head -n1)"
    [[ -z "$stray" ]] || corpus_fail "$stray is committed, but $tree is cache only: no copy may enter the tree"
    if [[ -d ".vendor-cache/$tree" ]]; then
      [[ "$(pins_digest ".vendor-cache/$tree" "$tree")" = "$want" ]] ||
        corpus_fail ".vendor-cache/$tree no longer hashes to $want; re-run the script"
    else
      say "note: .vendor-cache/$tree is absent (git-ignored); checked the provenance only"
    fi
  done
}

# What PROVENANCE.md says of tree $1: its title, source, status and licence.
about() {
  case "$1" in
    fido-ctap)
      cat << 'ABOUT'
# Provenance: FIDO Client to Authenticator Protocol v2.2 (cache only)

- Source: FIDO Alliance, "Client to Authenticator Protocol (CTAP)",
  Proposed Standard of 14 July 2025, the edition RFC 9864 and the W3C
  WebAuthn Level 3 Recommendation (`docs/specs/web-standards/`) cite
- What it is read for: the authenticator side of a passkey sign-in
  (`docs/ARCHITECTURE.md` 4.4); WebAuthn decides what OpenCash checks
- Licence: "Copyright © 2025 FIDO Alliance. All Rights Reserved." No
  reuse is granted, so it is cache only.
ABOUT
      ;;
    privacy-guidance)
      cat << 'ABOUT'
# Provenance: DPIA and processor guidance (cache only)

- Sources: the Autoriteit Persoonsgegevens' list of processing that always
  needs a DPIA, "Besluit inzake lijst van verwerkingen van persoonsgegevens
  waarvoor een gegevensbeschermingseffectbeoordeling (DPIA) verplicht is",
  Stcrt. 2019, 64418 (XML and PDF); Article 29 Working Party, "Guidelines on
  Data Protection Impact Assessment (DPIA)", WP248 rev.01 (4 October 2017),
  endorsed by the EDPB; EDPB Guidelines 07/2020 on the concepts of
  controller and processor in the GDPR, version 2.1 (7 July 2021)
- What it is read for: `docs/ARCHITECTURE.md` 4.11 (para. 149 of 07/2020 on
  a request to delete early) and 4.13 (the model DPIA, the WP248 criteria)
- Licence: WP248 and 07/2020 state none, so they are cache only. The AP
  list is a besluit published in the Staatscourant, free of copyright under
  Auteurswet art. 11; it is kept in this cache with the guidance it is read
  with.
ABOUT
      ;;
    congressus-kennisbank)
      cat << 'ABOUT'
# Provenance: Congressus kennisbank articles (cache only)

- Source: the Congressus help centre, <https://support.congressus.nl/nl/>,
  the articles `docs/ARCHITECTURE.md` 4.4, 4.5 and question 11 cite as
  "kennisbank <number>": sign-in with OpenID Connect, the OAuth2 app, the
  scopes, `acr` and `amr`, two-step verification, the API and its keys,
  the difference between the API and sign-in, webhooks, users and the
  rights of user groups, SEPA mandates and payments; and one Congressus
  discovery document, of a vereniging
  website that serves it publicly, for the endpoints, the scopes and the
  algorithms a Congressus issuer announces (`docs/ARCHITECTURE.md` 4.4,
  #45)
- Licence: none stated on the articles; Congressus's terms reserve all
  rights (`docs/specs/congressus-api/PROVENANCE.md`), so they are cache
  only. An article has no version, so its pin is the hash of its text
  on the fetch date; the discovery document is pinned on its bytes.
ABOUT
      ;;
    processor-terms)
      cat << 'ABOUT'
# Provenance: the terms of OpenCash's processors (cache only)

- Sources: Hetzner Online GmbH's data processing agreement (`DPA_en.pdf`),
  its technical and organisational measures and its list of
  subcontractors, with the data-protection and cloud FAQ pages of
  docs.hetzner.com; Sentry's Data Processing Addendum 5.1.0 (May 29,
  2024), its Subprocessors 2.3.0 (June 1, 2026) and the data storage
  location page; Google Cloud's Data Processing Addendum, which covers
  Google Workspace, the two Workspace admin help pages
  `docs/ARCHITECTURE.md` 4.13 cites (data regions, SMTP relay) and the
  page that names the Google entity a customer contracts with
- What it is read for: the sub-processors of the verwerkersovereenkomst
  (`docs/legal/verwerkersovereenkomst.md`, `docs/ARCHITECTURE.md` 4.13)
  and the hosting design (`docs/research/hosting.md`)
- Licence: the Hetzner and Sentry pages state "All Rights Reserved" or
  nothing, and Google's addendum and entity page state nothing, so they
  are cache only.
  The two Workspace help pages are CC BY 4.0 by their footer; they are
  kept in this cache with the terms they are read with.
ABOUT
      ;;
    case-law)
      cat << 'ABOUT'
# Provenance: case law the design cites (cache only)

- Sources: Rechtbank Overijssel 1 February 2017, ECLI:NL:RBOVE:2017:417,
  the open-data XML of data.rechtspraak.nl (an online service as a
  provider of a communication service, Sv 138g; `docs/ARCHITECTURE.md`
  4.14); Court of Justice of the EU 22 November 2022, joined cases C-37/20
  and C-601/20 (CELEX 62020CJ0037), the Dutch XHTML in Cellar (public
  access to the UBO register; `docs/ARCHITECTURE.md` 4.9); and the Court's
  judgments on data that reveal a special category (AVG art. 9;
  `docs/ARCHITECTURE.md` 4.13):
  C-184/20 of 1 August 2022 (ECLI:EU:C:2022:601, CELEX 62020CJ0184) and
  C-252/21 of 4 July 2023 (ECLI:EU:C:2023:537, CELEX 62021CJ0252), each
  the Dutch XHTML in Cellar
- Licence: a Dutch judgment is free of copyright (Auteurswet art. 11,
  "rechterlijke uitspraken"); the Court's judgments state no terms in the
  file. All are kept in this cache with the other cited documents.
ABOUT
      ;;
    signature-sources)
      cat << 'ABOUT'
# Provenance: the sources of the KvK extract check (cache only)

- Sources: ETSI EN 319 142-1 V1.2.1 and V1.3.1 (PAdES), EN 319 102-1
  V1.4.1 (signature validation), EN 319 412-5 V2.4.1 (QC statements) and
  TS 119 612 V2.4.1 (trusted lists); the KvK pages on the extract and on
  digitally certified documents; the Logius page on PKIoverheid
- What it is read for: the PAdES verifier (`crates/opencash-pades`) and
  the KvK extract check (`docs/ARCHITECTURE.md` 4.3)
- Licence: ETSI reserves reproduction ("No part of this document may be
  reproduced in any form, by any means and in any media, without the prior
  written authorization of ETSI"), so the standards
  are cache only; the KvK and Logius pages are kept in this cache with the
  standards they are read with.
ABOUT
      ;;
    ponto-connect)
      cat << 'ABOUT'
# Provenance: Ponto Connect documentation (cache only)

- Sources: the Isabel API Hub documentation at
  <https://documentation.isabel.eu/>, Ponto Connect v2: the services page
  (`/ponto-connect/2/products`: access authorization, token basics,
  synchronizations, billing), getting started, go live, the FAQ, the
  changelog with the v2 migration notes, the API reference
  (`/ponto-connect/2/api/curl`), the webhook fundamentals and webhook API
  reference (`/webhooks`) and the security page (`/security`: mutual TLS,
  HTTP signatures, idempotency); and from <https://documentation.myponto.com/>
  Ponto's terms and conditions v5.0 (`/en/terms-and-conditions/v5.0`) and
  the Ponto Connect integrations page (`/developers/connect-integrations`)
- What it is read for: the Ponto Connect bank link (#181,
  `docs/ARCHITECTURE.md` 5)
- Form: both sites are single-page applications whose text ships in
  JavaScript chunks with a content hash in their name; the cache holds
  those chunks as served (the API Hub's main bundle carries most of the API
  reference), each pinned on its bytes. A redeploy renames the chunks, so a
  refresh first finds the new names from the site's `index.html`.
- Licence: the API Hub states only "Copyright | Isabel nv/sa", and Ponto's
  terms keep every intellectual property right with Isabel; no reuse is
  granted, so it is cache only.
ABOUT
      ;;
    peppol-network)
      cat << 'ABOUT'
# Provenance: Peppol network sources (cache only)

- Sources: from the OpenPeppol Confluence, the Peppol Authority Specific
  Requirements of the Netherlands (the "Peppol Authority Specific
  Requirements" page), the Peppol Service Provider Agreement v4.0.2
  (approved 28 May 2025, the "Peppol Agreements" page) and Internal
  Regulations Part II, Use of the Peppol Network, v5.0.0 (approved
  7 October 2026, the "Internal Regulations" page); from peppol.nl the pages
  "Aansluiten op Peppol als softwareleverancier", "Aansluiten op Peppol via
  een serviceprovider" (the NPa list of service providers) and the news item
  "Kabinet kiest voor verplichte e-facturatie tussen bedrijven vanaf 2030";
  from peppolautoriteit.nl "Aanmelden als serviceprovider"
- What it is read for: receiving e-invoices over Peppol through the
  vereniging's own service provider (#1155, `docs/ARCHITECTURE.md` 5.3,
  `docs/research/peppol-providers.md`)
- Licence: the OpenPeppol documents state no licence for reuse, and the
  peppol.nl and NPa pages were not read for one, so it is cache only.
ABOUT
      ;;
    peppol-providers)
      cat << 'ABOUT'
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
ABOUT
      ;;
    retention-guidance)
      cat << 'ABOUT'
# Provenance: retention and file format guidance (cache only)

- Sources: Belastingdienst, "Uw geautomatiseerde administratie en de
  fiscale bewaarplicht", `AL 040 - 1Z*14FD` (July 2026), linked from
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/themaoverstijgend/brochures_en_publicaties/uw_geautomatiseerde_administratie_en_de_fiscale_bewaarplicht>;
  it supersedes al0401z13fd, whose URL answers 404. The Ondernemersplein
  page "Facturen maken en versturen", published by the Rijksdienst voor
  Ondernemend Nederland (RVO). Nationaal Archief, "National Archives of the
  Netherlands preferred and acceptable formats", version 1.0 (November
  2016), the English translation of the Dutch list
- What it is read for: whether a re-encoded receipt photo may stand in for
  the paper (section 2.2.2 of the brochure) and its format
  (`docs/research/document-storage.md`)
- Licence: the Belastingdienst puts its text under CC0 but excepts images,
  and the PDF embeds them; the Ondernemersplein disclaimer forbids copying
  without KVK's written consent; the Nationaal Archief's terms allow reuse
  "tenzij anders vermeld" under no named licence, and the PDF embeds its
  logo. All three are cache only.
ABOUT
      ;;
    switching-packages)
      cat << 'ABOUT'
# Provenance: help pages of the packages a vereniging switches from (cache only)

- Sources: e-Boekhouden.nl, "Auditfile" in its Boekhoudtermen, the page
  that describes its auditfile export (the menu path, the layout per week
  or per month, and the versions 2.0 and 3.2)
- What it is read for: the synthetic e-Boekhouden.nl auditfile that
  `tests/it/xaf_eboekhouden.rs` reads in, and the steps in the manual page
  on switching (#1376)
- Licence: "© 2002 - 2026 e-Boekhouden.nl"; the page grants no reuse, so it
  is cache only.
ABOUT
      ;;
  esac
}

# PROVENANCE.md on stdin without what moves on every fetch while the pins
# hold: the fetch date and the size of a page as served.
volatile_masked() {
  sed -E -e 's/^- Fetched: [0-9]{4}-[0-9]{2}-[0-9]{2} /- Fetched: DATE /' \
    -e 's/\([0-9]+ bytes as served\)/(SIZE bytes as served)/'
}

fetch() {
  local tree path want url got dest digest row
  for tree in "${trees[@]}"; do
    mkdir -p "$tmp/$tree"
    : > "$tmp/$tree.md"
  done
  while read -r tree path want url element; do
    mkdir -p "$tmp/$tree/$(dirname "$path")"
    say "$url"
    corpus_download "$url" "$tmp/$tree/$path" || die "download of $url failed"
    got="$(pin_of "$tmp/$tree/$path" "$element")" || die "$tree/$path has no <$element> element; the page changed, read it and re-pin"
    [[ "$got" = "$want" ]] ||
      die "$tree/$path pins to $got, the script records $want; the page changed, read it against its citations and re-pin"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- `%s` pin `%s`%s (%s bytes as served)\n  <%s>\n' \
      "$path" "$got" "${element:+ of its first \`<$element>\`}" \
      "$(wc -c < "$tmp/$tree/$path" | tr -d '[:space:]')" "$url" >> "$tmp/$tree.md"
  done <<< "$(file_list)"

  for tree in "${trees[@]}"; do
    row="$(row_of "$tree")"
    digest="$(pins_digest "$tmp/$tree" "$tree")"
    want="$(corpus_pin_sha256 "$(corpus_pin_cell "$row")")"
    [[ "$digest" = "$want" ]] || die "$tree hashes to $digest, the '$row' row pins $want; move the row with the file pins"
    rm -rf ".vendor-cache/${tree:?}"
    mkdir -p .vendor-cache
    mv "$tmp/$tree" ".vendor-cache/$tree"
    dest="docs/specs/$tree"
    mkdir -p "$dest"
    {
      cat << 'PROV'
<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

PROV
      about "$tree"
      cat << PROV
- Fetched: $fetched by \`scripts/vendor/cached-pages.sh\` into the
  git-ignored \`.vendor-cache/$tree/\`. **No copy may be committed**:
  \`scripts/checks/versions.sh\` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: \`$digest\`
  (the "$row" row; sha256 over the sorted \`pin  path\` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

PROV
      cat "$tmp/$tree.md"
      cat << PROV

## Refresh

1. Run \`scripts/vendor/cached-pages.sh\`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "$row" row.
2. Run \`scripts/checks/versions.sh\`.
PROV
    } > "$tmp/$tree.provenance"
    if [[ -f "$dest/PROVENANCE.md" ]] &&
      [[ "$(volatile_masked < "$dest/PROVENANCE.md")" = "$(volatile_masked < "$tmp/$tree.provenance")" ]]; then
      say "$tree: no pin moved, PROVENANCE.md kept"
    else
      mv "$tmp/$tree.provenance" "$dest/PROVENANCE.md"
    fi
    say "$tree: $(corpus_file_count ".vendor-cache/$tree") files cached, digest $digest"
  done
}

# Pins three synthetic versions of a page: the navigation changed keeps the
# pin of its <main>, a changed clause moves it, and a page without the element
# fails.
self_test() {
  local work
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  fail() {
    echo "cached-pages: self-test FAILED: $*" >&2
    exit 1
  }
  page() {
    printf '<html><nav>%s</nav><main><h1>Addendum</h1><p>%s</p><time datetime="2026-01-01">today</time></main><footer>%s</footer></html>\n' "$@"
  }
  page 'Products Pricing' 'Sentry processes data in the EU.' 'Last updated 2026-12-10' > "$work/a.html"
  page 'Products Seer New Pricing' 'Sentry processes data in the EU.' 'Last updated 2026-12-17' > "$work/b.html"
  page 'Products Pricing' 'Sentry processes data in the US.' 'Last updated 2026-12-10' > "$work/c.html"
  printf '<html><body><p>Sentry processes data in the EU.</p></body></html>\n' > "$work/d.html"
  [[ "$(pin_of "$work/a.html" main)" = "$(pin_of "$work/b.html" main)" ]] ||
    fail "a change to the navigation and footer moved the pin of <main>"
  [[ "$(pin_of "$work/a.html" main)" != "$(pin_of "$work/c.html" main)" ]] ||
    fail "a changed clause in <main> kept its pin"
  [[ "$(pin_of "$work/a.html")" != "$(pin_of "$work/b.html")" ]] ||
    fail "a page without an element kept its pin when its navigation changed"
  (pin_of "$work/d.html" main) > /dev/null 2>&1 && fail "a page without <main> was pinned"
  [[ "$(printf -- '- Fetched: 2026-12-18 by x\n- a.html pin 1 (99858 bytes as served)\n' | volatile_masked)" = \
    "$(printf -- '- Fetched: 2027-01-05 by x\n- a.html pin 1 (99852 bytes as served)\n' | volatile_masked)" ]] ||
    fail "a new fetch date or page size with the same pin would restamp PROVENANCE.md"
  [[ "$(printf -- '- a.html pin 1 (9 bytes as served)\n' | volatile_masked)" != \
    "$(printf -- '- a.html pin 2 (9 bytes as served)\n' | volatile_masked)" ]] ||
    fail "a moved pin would keep the old PROVENANCE.md"
  say "self-test passed"
}

case "${1:-}" in
  --self-test)
    corpus_require shasum awk perl
    self_test
    exit 0
    ;;
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "${trees[*]} (cache only) at the digests $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/cached-pages.sh [--check | --self-test]" ;;
esac

corpus_require curl shasum awk perl

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
