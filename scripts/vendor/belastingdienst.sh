#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/belastingdienst.sh
#
# Vendors the Belastingdienst sources into docs/specs/belastingdienst/:
#
#   pages/  the guidance pages of belastingdienst.nl and its Stichting en
#           Vereniging Loket listed below (btw and
#           vpb for stichtingen and verenigingen, tarieven, vrijstellingen,
#           KOR, aangiftetijdvak, btw-id and ob-nummer, bewaarplicht, ANBI,
#           the rubrieken of the aangifte for verlegde btw and purchases
#           from abroad),
#           each pinned here by URL and sha256 and, as a set, by the tree
#           digest of the "Belastingdienst guidance pages" row of
#           docs/VERSIONS.md. A page has no dated URL, so the sha256 is the
#           pin: an edited page fails the run and is read before re-pinning.
#           The WordPress pages of odb.belastingdienst.nl and the Loket carry a nonce that
#           rotates every few hours and asset links whose `?ver=` query
#           moves with every plugin or theme update, so every pin and the
#           tree digest hash the page with the nonce and the `ver` values
#           blanked (page_normalize); the file itself stays verbatim as
#           served.
#           A page of an earlier year (the vrijwilligersregeling of 2024
#           and 2025, whose amounts the live page no longer states) comes
#           from its dated Internet Archive capture, fetched with `id_` so
#           the bytes are the page as the Belastingdienst served it.
#   odb/    for every `Belastingdienst ODB ...` row, the versioned
#           documentation package of Ondersteuning Digitaal Berichtenverkeer
#           (odb.belastingdienst.nl) for one aangifte stream or for the XML
#           Auditfile Financieel (XAF): the ZIP, pinned
#           by URL and sha256, is cached in .vendor-cache/belastingdienst/
#           and only its machine-readable, image-free members that define
#           the aangifte's rubrieken and rules (gegevensspecificaties incl.
#           RegelSpraak, XBRL Formula, mappings, parameters, the XAF schema
#           and its test auditfile: xml, csv, xlsx, html, xbrl, xsd, xaf) are
#           committed, byte for byte as the ZIP holds them.
#           OpenCash reports and never files, so the Digipoort-only members
#           (the response message XSD, example messages, test facilities,
#           dialogue models) stay cache only.
#
# Both sites put their text under CC0 but except images; the HTML pages
# reference images without embedding them, while the PDFs in the ZIPs embed
# them, so PDFs and nested ZIPs stay cache only. See PROVENANCE.md.
#
# Usage:
#   scripts/vendor/belastingdienst.sh          fetch, cache and stamp
#   scripts/vendor/belastingdienst.sh --check  fetch nothing; hash the
#                                              vendored pages and members
#
# Requires: curl, shasum, awk, sed, unzip.
#
# No specification governs this file: our own design (the vendoring and
# cache rules of .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/belastingdienst"
cache=".vendor-cache/belastingdienst"
pages_item="Belastingdienst guidance pages"
odb_prefix="Belastingdienst ODB "
# The members of an ODB package that are committed; everything else is cache
# only. The filing-only members are left out (OpenCash never files).
member_pattern='\.(xml|csv|xlsx|html|xbrl|xsd|xaf)$'
filing_only='^(Dialoogmodel|Testvoorzieningen|Known errors)/|Responsemessage|Voorbeeldberichten'

# The pages, one per line: `name sha256 url` (the URL after redirects).
page_list() {
  cat << 'PAGES'
copyright 8f1e993d7ca1235931b3b58c3dda00a0a77ccb0bf4f4512db742042b4299b0be https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/niet_in_enig_menu/prive/copyright
sv-index f9fb00d13f4286ddd330b0bb73cf182eec8ec199201f37042eb067369f06aa4f https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/stichtingen_en_verenigingen
sv-belastingplicht e1ab2aef92608795a15e586e31c5eebe2cfda9e3e0a3f947743ca6fd7270a4a1 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/belastingplicht/
sv-omzet-en-btw 0e1b6321ce19194ca01444e699ab7dfa875e51ddf09e8c9ba1fcf42e6e4e62c1 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/omzet-en-btw/
sv-winst-en-vpb 3c94601632d11e40c8fb6560b32374a72669db2fddeb084b56b60dfdc4486ee8 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/winst-en-vennootschapsbelasting/
sv-vrijwilligers ad8e39c06790b94d86a05daf5780c6df08aec566a39357f4f0e3652035213de8 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/
sv-vrijwilligersregeling c7dabca73c079ad8e957e2c38c7ccb4419acf7a9961cd7b468139717bbbff539 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling
sv-vrijwilligersregeling-2024 b1ff93d01393acaee44cdf38cc1fdc41738b4f5031bd3a10996cf1e79971763b https://web.archive.org/web/20240714052950id_/https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling
sv-vrijwilligersregeling-2025 ab0eaf455678839e8ef433cdd525f4ce431c0ee085d8119e110b98d367de823d https://web.archive.org/web/20250514182842id_/https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/vrijwilligers-personeel-en-loonheffingen/vrijwilligersregeling
sv-giften 5023bbf7b99a28c2653c6357b677baae8b942ad8471829a34305e908053c45b8 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/giften-en-erfenissen/
sv-als-er-iets-verandert 83bdfe66c674653106837d2b5de01aa19f630befe664358c298c5238ba93510d https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/als-er-iets-verandert/
sv-check afd59ef418770d2314832bb79f0235f5a3f31dc396c1e4aa398a2d692980f1ce https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/hulpmiddel-check-voor-stichtingen-en-verenigingen
vpb-belastingplicht 85ee3422217cfb9b38d33ea40bf03af9542e84224814d8f8fb173bd9f226f328 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/
vpb-sv-wanneer-aangifte aa78a2fa8a7a5577626448a167e6a49dc6828ac88686292a0b327cda605ac6e4 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/wanneer_aangifte_vpb_doen
vpb-sv-vrijstelling 5e5f87248288377f7fa0df2c21d89a6f04ac46152e0c0130b71678339d449047 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/winst/vennootschapsbelasting/belastingplicht_en_aangifte/wanneer_moet_een_stichting_vereniging_of_vergelijkbare_organisatie_aangifte_doen/vrijstelling
btw-berekenen becc039c135c62591756a0325dee9fd99057df803c324aca9006f445fe8c4fd2 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_berekenen_aan_uw_klanten/btw_berekenen_aan_uw_klanten
btw-tarief-diensten-9 bd8a48347b9cff92a83634251046f8379213160868f84cf6168463109ccdf9c1 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/diensten_9_btw/diensten_met_9_btw
btw-tarief-goederen-9 badad58a43a5cc7ab1ca33391c8bb2cc2641b5ea141682c0b174acf2b0bd9091 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/goederen_9_btw/goederen_met_9_btw
btw-vrijstellingen 612a8bfe0a355c6e567e79944900d15c00eb9d2505a31039017a9d73a30c57ad https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstellingen
btw-vrijstelling-sport 56a3c4cdfb8fcfa3a2bd56db768b65a036a6feb48760cdc705279841c800fa34 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sportorganisaties/vrijstelling_voor_sportorganisaties_en_sportclubs
btw-vrijstelling-fondsenwerving af267fe863cd671abaf606fc0a39d1882d88532fdc1d1aa1d00fb1d3a8d32a44 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/fondsenwervende_activiteiten/vrijstelling_voor_fondsenwervende_activiteiten
btw-vrijstelling-kantines 21ffb0e6021da189b71ea956141d35a640aed3d5f84c1b862b5e1df4cc532d0e https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_levering_eten_en_drinken_in_kantines_van_verenigingen_scholen_en_instellingen
btw-vrijstelling-sociaal-cultureel da04bde77aba5aa898ab24b02117bef415a2ba4597cd9d539414065d07241116 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/sociaal_culturele_instellingen/vrijstelling_voor_sociaal_culturele_instellingen
btw-vrijstelling-kansspelen 69a40d147819f3609062f826a1e946eb72de01b9dacf52ea63df8288dccfdbc3 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/vrijstelling_voor_kansspelen
btw-kor 18b4ff6729ac02667ece471b51735e9afba07dda0437514dd2d1115336e647d7 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/kleineondernemersregeling
btw-kor-voorwaarden 2b0b558b28b800ed09464a39125ebc2df1b5bb453f25ee8035f33f4846b155e0 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/kor-voorwaarden
btw-kor-meedoen 46ef940a5e92726ec0b2c0b3695857599f0b72431c15bf4903e7bc01b100396e https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/hoe_werkt_de_btw/kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling/wat-betekent-meedoen-met-de-kleineondernemersregeling
btw-aangiftetijdvak 9a4b3b360f16edc6754ab6f6c94205c5b4f01ff65bbe1c4ae0a3748609c24113 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/wijziging-aangiftetijdvak-btw
btw-altijd-aangifte 89d91636478650e2cd4e5324b244f230fb59bad33e9d983584da9605c98bc309 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/moet-ik-altijd-btw-aangifte-doen
btw-aangifte-invullen f4fc58ce8ce9a0a8925ab39d75b7e343a6bc0799dfb6236f817dd2fb987c5808 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/ik-moet-btw-aangifte-doen-hoe-vul-ik-die-in
btw-uiterste-data 908fd0ef063741cf941dd68d6f0c4c2b30b0e3c6c7b71778e03074f82700ca73 https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/uiterste-aangifte-en-betaaldatums
btw-id 7f08510e7d89711e1ef6d1e41468c619ce013ec3ca0d566a361522b9a22ae10e https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/btw-identificatienummer-en-omzetbelastingnummer
btw-aftrek-belast-vrijgesteld 82b86be39d514214cc84f5718d2fc09e2876fd200729638d6c67d53ba8860c2b https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/belaste_en_vrijgestelde_omzet/
btw-aftrek-bepalen aa9c5206bed387485cea162b77a4c959b2fb664160130286a4b27c4fbecb3c2a https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/belaste_en_vrijgestelde_omzet/inschatting_van_het_gebruik2/inschatting_van_het_gebruik
btw-herziening-niet-investering 48c71f7e1838d2da9bbeedd56187a7d2f4f2da69cc15ddcbbb14a77c72188db4 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/belaste_en_vrijgestelde_omzet/inschatting_van_het_gebruik2/herziening_aftrek_niet_investeringsgoederen_en_diensten
btw-vrijgesteld-leveren e8e3f241615f5ff19e7d500bd3dda2dbedb959c8a15723d7dc9ec95764c3ee9e https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/tarieven_en_vrijstellingen/vrijstellingen/wat_moet_u_doen_als_u_vrijgestelde_goederen_of_diensten_levert
btw-aangifte-corrigeren a8bc36a05082119992f80701055ae9f473b53abe7210041f5dadccc907709b10 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aangifte_doen_en_betalen/aangifte_corrigeren/
administratie-bewaren 8ef5505ac4c63ed8d3cc5e7ea6e301b7f5b37a953af8e7d6eae0741377502d95 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/hoelang-moet-u-gegevens-bewaren
administratie-opzetten 4c5784b0df4044ff022def0c9e3d796357386804c92d497cffee1beaf8fc33c9 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/ondernemen/administratie/een_administratie_opzetten
anbi-voorwaarden f2c7d5a1daf45cb9060fac505359b1e48800b2dbcd4c9103c461a47e51e14077 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/goede_doelen/algemeen_nut_beogende_instellingen/aan_welke_voorwaarden_moet_een_anbi_voldoen/
sv-copyright 59145b218d6dd970771d24cd32718d45f037fa17982ef1810e19818f748cf3b7 https://stichtingenvereniging.belastingdienst.nl/copyright/
sv-aftrek-voorbelasting 67c3c2b7f72d2d841fd706d01d377f5f8d8fb88d33b6fa4c8751a87f77c12fdb https://stichtingenvereniging.belastingdienst.nl/aangifte/aangifte-omzetbelasting/aftrek-voorbelasting/
sv-invullen-rubrieken d174f00305f471b381c6348fb01896fabcfe8462f6c420c1e6a1177289c2a491 https://stichtingenvereniging.belastingdienst.nl/aangifte/aangifte-omzetbelasting/invullen-rubrieken/
btw-verlegde-btw-aftrekken 2e7c5a728efeb368df7a382c39f9d6b0721a85d6e4055e9ff500afa7bc718476 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/btw_aftrekken/welke_btw_is_aftrekbaar/verlegde_btw_aftrekken
btw-aangifte-eu-afnemen 09aab7aa1f648c03fa140689b31c056cf76527bf5af6bf4b9fd86e4c49b35763 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/zakendoen_met_het_buitenland/goederen_en_diensten_afnemen_uit_andere_eu_landen/aangifte_doen/aangifte-doen-van-goederen-en-diensten-uit-andere-eu-landen
btw-aangifte-niet-eu-diensten 6c1d02900b302ff7651647f02448aeafaa7a26a551461a1ac03da8b11ca3b3e4 https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/btw/zakendoen_met_het_buitenland/zakendoen_buiten_de_eu/aangifte_doen_als_u_zakendoet_buiten_de_eu/aangifte_doen_als_u_diensten_afneemt_van_leveranciers_uit_niet_eu_landen
odb-copyright f6e0647dfb991085d12631ded3bdd23d25ccd5b5045b7a082ec6ddb808ec8e18 https://odb.belastingdienst.nl/copyright/
PAGES
}

# Writes page $1 to $2 with the WordPress nonce values blanked
# (`var wtBlocks = {"nonce":"..."`, `"restNonce":"..."`) and the value of every `ver` query of an
# asset link blanked (`style.css?ver=2.5.21`, `&#038;ver=...`): the parts of a
# WordPress page that change between two fetches of the same text.
page_normalize() {
  sed -E -e 's/("(nonce|restNonce)":")[0-9a-f]+"/\1"/g' \
    -e "s/((\?|&|&#038;|&amp;)ver=)[^\"'&#[:space:]]+/\1/g" "$1" > "$2"
}

# The pin of page $1: the sha256 of its normalized bytes.
page_sha256() {
  page_normalize "$1" "$tmp/normalized.html"
  corpus_sha256 "$tmp/normalized.html"
}

# The tree digest of the pages directory $1, over the normalized pages.
pages_digest() {
  local path
  mkdir -p "$tmp/normalized-pages"
  find "$tmp/normalized-pages" -type f -delete
  for path in "$1"/*.html; do
    page_normalize "$path" "$tmp/normalized-pages/${path##*/}"
  done
  corpus_tree_digest "$tmp/normalized-pages"
}

# One line per pinned ODB package: `base url sha256`.
odb_pins() {
  local item pin url sha base
  while IFS= read -r item; do
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    grep -qE '^https://odb\.belastingdienst\.nl/wp-content/uploads/[0-9]{4}/[0-9]{2}/[^/]+-v-?[0-9]+(\.[0-9]+)*\.zip$' <<< "$url" ||
      die "the '$item' row names no versioned ODB package URL: '$url'"
    sha="$(corpus_pin_sha256 "$pin")"
    base="${url##*/}"
    printf '%s %s %s\n' "${base%.zip}" "$url" "$sha"
  done < <(corpus_pin_items "$odb_prefix")
}

check() {
  local name want url got path base listed pages
  corpus_check_provenance "$dest"
  pages="$(page_list)"
  while read -r name want url; do
    if [[ -f "$dest/pages/$name.html" ]]; then
      got="$(page_sha256 "$dest/pages/$name.html")"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/pages/$name.html hashes to $got, the script pins $want"
    else
      corpus_fail "$dest/pages/$name.html is missing"
    fi
  done <<< "$pages"
  for path in "$dest"/pages/*; do
    name="${path##*/}"
    grep -qE "^${name%.html} " <<< "$pages" || corpus_fail "$path is not pinned in scripts/vendor/belastingdienst.sh"
  done
  want="$(corpus_pin_sha256 "$(corpus_pin_cell "$pages_item")")"
  got="$(pages_digest "$dest/pages")"
  [[ "$got" = "$want" ]] || corpus_fail "$dest/pages hashes to $got, $corpus_matrix pins $want"

  listed="$(odb_pins)"
  while read -r base url want; do
    [[ -n "$base" ]] || continue
    corpus_check_pin "$dest/PROVENANCE.md" "Package $base" "$want"
    if [[ ! -d "$dest/odb/$base" ]]; then
      corpus_fail "$dest/odb/$base is missing"
      continue
    fi
    corpus_check_tree "$dest/odb/$base" "$dest/PROVENANCE.md" "Members digest $base"
    if [[ -f "$cache/$base.zip" ]]; then
      got="$(corpus_sha256 "$cache/$base.zip")"
      [[ "$got" = "$want" ]] || corpus_fail "$cache/$base.zip hashes to $got, $corpus_matrix pins $want"
    fi
  done <<< "$listed"
  for path in "$dest"/odb/*; do
    [[ -e "$path" ]] || continue
    grep -qE "^${path##*/} " <<< "$listed" || corpus_fail "$path is not pinned in $corpus_matrix"
  done
  while IFS= read -r path; do
    corpus_fail "$path is in the tree; PDFs and nested ZIPs of the ODB packages are cache only"
  done < <(find "$dest" -type f \( -iname '*.pdf' -o -iname '*.zip' \))
  for path in "$dest"/*; do
    case "${path##*/}" in
      PROVENANCE.md | pages | odb) ;;
      *) corpus_fail "$path is not part of the corpus" ;;
    esac
  done
}

fetch() {
  local name want url got base members m digest
  mkdir -p "$tmp/pages" "$cache"
  : > "$tmp/pages.md"
  while read -r name want url; do
    say "$url"
    corpus_download "$url" "$tmp/pages/$name.html" || die "download of $url failed"
    got="$(page_sha256 "$tmp/pages/$name.html")"
    [[ "$got" = "$want" ]] ||
      die "$name.html hashes to $got, the script pins $want; the page changed, read it against docs/rules-as-code.md and re-pin"
    if grep -qiE '<img[^>]+src="data:' "$tmp/pages/$name.html"; then
      die "$name.html embeds an image, which the CC0 grant excepts"
    fi
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- `pages/%s.html` sha256 `%s`\n  <%s>\n' "$name" "$got" "$url" >> "$tmp/pages.md"
  done <<< "$(page_list)"
  digest="$(pages_digest "$tmp/pages")"
  want="$(corpus_pin_sha256 "$(corpus_pin_cell "$pages_item")")"
  [[ "$digest" = "$want" ]] || die "the pages hash to $digest, the '$pages_item' row pins $want; move the row with the page pins"

  : > "$tmp/odb.md"
  while read -r base url want; do
    [[ -n "$base" ]] || continue
    say "$url"
    corpus_download "$url" "$tmp/$base.zip" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/$base.zip")"
    [[ "$got" = "$want" ]] || die "$base.zip hashes to $got, the pin records $want; ODB replaced it, read the new version and re-pin"
    cp "$tmp/$base.zip" "$cache/$base.zip"
    members="$(unzip -Z1 "$tmp/$base.zip" | grep -vE '/$' | grep -iE "$member_pattern" | grep -vE "$filing_only" || true)"
    [[ -n "$members" ]] || die "$base.zip has no machine-readable members"
    mkdir -p "$tmp/odb/$base"
    while IFS= read -r m; do
      mkdir -p "$tmp/odb/$base/$(dirname "$m")"
      unzip -p "$tmp/$base.zip" "$m" > "$tmp/odb/$base/$m"
    done <<< "$members"
    digest="$(corpus_tree_digest "$tmp/odb/$base")"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    {
      printf -- '- Package %s: `%s` sha256 `%s` (%s bytes; cached as `%s/%s.zip`)\n' \
        "$base" "$url" "$got" "$(wc -c < "$tmp/$base.zip" | tr -d '[:space:]')" "$cache" "$base"
      printf -- '- Members digest %s: `%s` (%s of its %s files committed;\n  the PDFs, nested ZIPs and filing-only members stay cache only)\n' \
        "$base" "$digest" "$(corpus_file_count "$tmp/odb/$base")" \
        "$(unzip -Z1 "$tmp/$base.zip" | grep -cvE '/$')"
    } >> "$tmp/odb.md"
  done <<< "$(odb_pins)"

  rm -rf "$dest"
  mkdir -p "$dest"
  cp -R "$tmp/pages" "$dest/pages"
  if [[ -d "$tmp/odb" ]]; then cp -R "$tmp/odb" "$dest/odb"; fi

  {
    cat << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: Belastingdienst guidance and ODB specifications

Vendored verbatim by \`scripts/vendor/belastingdienst.sh\`. Never edit a file
here: change the pin and re-run the script.

- Source: <https://www.belastingdienst.nl/> and
  <https://stichtingenvereniging.belastingdienst.nl/> (the Stichting en
  Vereniging Loket; guidance pages) and <https://odb.belastingdienst.nl/> (Ondersteuning Digitaal Berichtenverkeer,
  the documentation for software that files through Digipoort); a page of an
  earlier year from its dated capture on <https://web.archive.org/>, as served
  by the Belastingdienst on the capture date
- Fetched: $fetched
- Pages: $(corpus_file_count "$dest/pages"), each pinned by URL and sha256 in
  the script; their tree digest is the "$pages_item" row. Each sha256 and
  the tree digest hash the page with the value of its WordPress nonce
  (\`"nonce":"..."\`) and the value of every \`ver\` query of an asset
  link (\`style.css?ver=...\`) blanked, because the WordPress sites rotate
  that nonce and move those versions with each plugin or theme update
  between fetches of the same text; the files are the bytes as served on
  the fetch date
- Licence: CC0 1.0 for text. The Belastingdienst copyright page
  (vendored as \`pages/copyright.html\`), read on 2026-12-14: "Op de tekst
  van belastingdienst.nl is de Creative Commons Zero verklaring (CC0 Public
  Domain) van toepassing. Dit betekent dat u de inhoud mag kopiëren,
  aanpassen en verspreiden, zowel voor commerciële als niet-commerciële
  doeleinden. Tenzij bij een bepaald onderdeel anders staat vermeld." and
  "De CC0-verklaring geldt niet voor foto's, video's, infographics en alle
  andere vormen van beeld op deze website." Reuse must never suggest the
  Belastingdienst reviewed or approved our version. The ODB copyright page
  (vendored as \`pages/odb-copyright.html\`): "Op de tekst van deze website
  is de Creative Commons Zero verklaring (CC0 Public Domain) van
  toepassing. Dit betekent dat wij elke vorm van hergebruik van de tekst
  toestaan, tenzij bij een bepaald onderdeel anders staat vermeld." The
  Stichting en Vereniging Loket's copyright page (vendored as
  \`pages/sv-copyright.html\`), read on 2026-12-17, states the same
  sentence for its own text. No vendored member states other terms; the PDFs of the XAF package state
  "© XML Platform" and stay cache only like every PDF. The HTML pages only reference images
  (the logo, screenshots) and none is vendored; the ODB PDFs embed images,
  so the PDFs and the nested ZIPs stay in \`$cache/\` and are never
  committed.
- Status: guidance, not law. Where a page and the law in
  \`docs/specs/wetten-overheid/\` differ, the law governs and the difference
  is an issue to raise.

## Pages

PROV
    cat "$tmp/pages.md"
    cat << PROV

## ODB packages

PROV
    cat "$tmp/odb.md"
    cat << PROV

## Refresh

1. Pages: re-run the script; a changed page fails with its name. Read the
   change against \`docs/rules-as-code.md\`, update its sha256 in the script
   and the tree digest of the "$pages_item" row.
2. ODB: read <https://odb.belastingdienst.nl/documentatie/> for a new
   version (vNN) of a pinned stream or the next tax year's stream, and add
   or move its \`$odb_prefix...\` row to the ZIP URL and sha256.
3. Run \`scripts/vendor/belastingdienst.sh\` and \`scripts/checks/versions.sh\`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(corpus_file_count "$dest/pages") pages and $(find "$dest/odb" -type f 2> /dev/null | wc -l | tr -d '[:space:]') ODB members vendored"
}

tmp="$(mktemp -d)"
trap 'rm -r "$tmp"' EXIT

case "${1:-}" in
  --check)
    corpus_require shasum awk sed
    check
    corpus_check_done "$dest at its pinned pages and ODB packages"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/belastingdienst.sh [--check]" ;;
esac

corpus_require curl shasum awk unzip sed

fetched="$(corpus_fetched)"

fetch
