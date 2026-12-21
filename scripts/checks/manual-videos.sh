#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Manual video guard: every instruction video under docs-site/public/videos/
# has its WebVTT caption track, the manual of its language shows both, and
# every video or track a manual page names exists. A recording is never
# byte-identical to the last one, so this checks the files and their use,
# not their content; `npm run videos:manual` records them again.
# No specification governs this: our own design.
#
#   scripts/checks/manual-videos.sh             check the tree
#   scripts/checks/manual-videos.sh --self-test prove a missing track or reference is refused
#
# Exit 0 when every video is in place, 1 naming each problem.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

# The manual pages of language $1 in tree $2.
pages() {
  case "$1" in
    nl) echo "$2/docs-site/handleiding" ;;
    en) echo "$2/docs-site/en/manual" ;;
  esac
}

check() {
  local tree="$1" failed=0 video lang name track ref
  for video in "$tree"/docs-site/public/videos/*/*.webm; do
    [[ -e "$video" ]] || continue
    lang="$(basename "$(dirname "$video")")"
    name="$(basename "$video" .webm)"
    track="${video%.webm}.vtt"
    if [[ ! -f "$track" || "$(head -1 "$track")" != WEBVTT* ]]; then
      echo "manual-videos: /videos/$lang/$name.webm has no WebVTT track $name.vtt" >&2
      failed=1
    fi
    for ref in "/videos/$lang/$name.webm" "/videos/$lang/$name.vtt"; do
      if ! grep -rqF "$ref" "$(pages "$lang" "$tree")" 2>/dev/null; then
        echo "manual-videos: no page of the $lang manual shows $ref" >&2
        failed=1
      fi
    done
  done
  while IFS= read -r ref; do
    if [[ ! -f "$tree/docs-site/public$ref" ]]; then
      echo "manual-videos: a manual page names $ref, which does not exist" >&2
      failed=1
    fi
  done < <(grep -rhoE '/videos/[a-z]+/[a-z0-9-]+\.(webm|vtt)' "$tree/docs-site/handleiding" "$tree/docs-site/en" 2>/dev/null | sort -u)
  [[ "$failed" -eq 0 ]] || return 1
  echo "manual-videos: OK, every video has its track and its page."
}

self_test() {
  local work tree
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  tree="$work/repo"
  mkdir -p "$tree/docs-site/public/videos/nl" "$tree/docs-site/handleiding" "$tree/docs-site/en/manual"
  fail() {
    echo "manual-videos: self-test FAILED: $*" >&2
    exit 1
  }
  printf 'webm' >"$tree/docs-site/public/videos/nl/boeken.webm"
  printf 'WEBVTT\n' >"$tree/docs-site/public/videos/nl/boeken.vtt"
  printf '<video src="/videos/nl/boeken.webm"><track src="/videos/nl/boeken.vtt"></video>\n' \
    >"$tree/docs-site/handleiding/boeken.md"
  check "$tree" >/dev/null 2>&1 || fail "a video with its track and page was refused"
  printf 'nothing\n' >"$tree/docs-site/public/videos/nl/boeken.vtt"
  if check "$tree" >/dev/null 2>&1; then fail "a track without WEBVTT passed"; fi
  printf 'WEBVTT\n' >"$tree/docs-site/public/videos/nl/boeken.vtt"
  printf 'no video here\n' >"$tree/docs-site/handleiding/boeken.md"
  if check "$tree" >/dev/null 2>&1; then fail "a video no page shows passed"; fi
  printf '<video src="/videos/nl/boeken.webm"><track src="/videos/nl/boeken.vtt"></video>\n' \
    >"$tree/docs-site/handleiding/boeken.md"
  printf '<video src="/videos/en/booking.webm"></video>\n' >"$tree/docs-site/en/manual/booking.md"
  if check "$tree" >/dev/null 2>"$work/err"; then fail "a reference to a missing video passed"; fi
  grep -qF '/videos/en/booking.webm' "$work/err" || fail "the refusal did not name the missing file"
  echo "manual-videos: self-test OK."
}

case "${1:-}" in
  --self-test) self_test ;;
  "") check "$root" ;;
  *)
    echo "usage: $0 [--self-test]" >&2
    exit 2
    ;;
esac
