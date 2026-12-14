# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck shell=bash
# Shared helpers for the scripts under scripts/vendor/.
#
# Each vendor script sources this file, reads its pin from a row of
# docs/VERSIONS.md, fetches exactly that pin (a GitHub commit as a tarball
# from codeload.github.com, whose top directory names the commit, or one file
# by URL checked against its recorded hash), and writes the bytes verbatim
# under docs/specs/<name>/ beside a PROVENANCE.md. Re-running with an
# unchanged pin reproduces the tree byte for byte; only the fetch date in
# PROVENANCE.md moves.
#
# With --check a script fetches nothing: it reads its PROVENANCE.md back
# against its row of docs/VERSIONS.md and hashes the vendored bytes again
# (the corpus_check_* helpers below). scripts/checks/versions.sh runs every
# script's --check.
#
# Requires: curl, tar, shasum, jq (the fetch); shasum and awk (the check).
#
# No specification governs this file: our own design, ported from the
# SMART on openEHR launcher, itself ported from the vendoring scripts of
# FerroHEALTH/FerroSMART.

corpus_ua="opencash-vendor (scripts/vendor)"
corpus_matrix="docs/VERSIONS.md"
# The sourcing script names every message, so a failure says which corpus it
# belongs to.
corpus_script="$(basename "${BASH_SOURCE[1]:-${BASH_SOURCE[0]}}" .sh)"
corpus_failures=0

die() {
  printf '%s: %s\n' "$corpus_script" "$*" >&2
  exit 1
}

say() { printf '%s: %s\n' "$corpus_script" "$*"; }

# Records a check failure and goes on, so one run reports every mismatch.
corpus_fail() {
  printf '%s: %s\n' "$corpus_script" "$*" >&2
  corpus_failures=$((corpus_failures + 1))
}

# Ends a --check run: exit 1 when any corpus_fail was recorded.
corpus_check_done() {
  local what="$1"
  [[ "$corpus_failures" -eq 0 ]] || die "$corpus_failures mismatch(es); re-run the script to re-vendor, never edit by hand"
  say "ok: $what"
}

corpus_require() {
  local tool
  for tool in "$@"; do
    command -v "$tool" > /dev/null 2>&1 || die "missing required tool: $tool"
  done
}

# The Pin cell of the docs/VERSIONS.md row whose Item cell is $1, backticks
# removed. This is the single source of truth for every pin.
corpus_pin_cell() {
  local item="$1" cell
  cell="$(awk -F'|' -v item="$item" '
    NF >= 3 {
      k = $2; v = $3
      gsub(/`/, "", k); gsub(/`/, "", v)
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", k)
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", v)
      if (k == item) { print v; exit }
    }
  ' "$corpus_matrix")"
  [[ -n "$cell" ]] || die "$corpus_matrix has no '$item' row"
  printf '%s\n' "$cell"
}

# Every Item cell of docs/VERSIONS.md that opens with the prefix $1, one per
# line, backticks removed.
corpus_pin_items() {
  local prefix="$1"
  awk -F'|' -v prefix="$prefix" '
    NF >= 3 {
      k = $2
      gsub(/`/, "", k)
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", k)
      if (index(k, prefix) == 1) print k
    }
  ' "$corpus_matrix"
}

# The owner/repo a pin cell names: its first token.
corpus_pin_repo() {
  local pin="$1" repo
  repo="$(awk '{ print $1; exit }' <<< "$pin")"
  case "$repo" in
    */*) printf '%s\n' "$repo" ;;
    *) die "the pin '$pin' does not open with an owner/repo" ;;
  esac
}

# The token after the word $1 in the pin cell $2, without trailing
# punctuation.
corpus_pin_field() {
  local key="$1" pin="$2"
  awk -v key="$key" '{
    for (i = 1; i < NF; i++) {
      if ($i == key) { t = $(i + 1); gsub(/[,.;:)]+$/, "", t); print t; exit }
    }
  }' <<< "$pin"
}

# The 40-hex commit after the word `commit` in the pin cell $1.
corpus_pin_commit() {
  local pin="$1" commit
  commit="$(corpus_pin_field commit "$pin")"
  grep -qE '^[0-9a-f]{40}$' <<< "$commit" || die "the pin '$pin' names no commit"
  printf '%s\n' "$commit"
}

# The 64-hex digest after the word `sha256` in the pin cell $1.
corpus_pin_sha256() {
  local pin="$1" sha
  sha="$(corpus_pin_field sha256 "$pin")"
  grep -qE '^[0-9a-f]{64}$' <<< "$sha" || die "the pin '$pin' names no sha256"
  printf '%s\n' "$sha"
}

corpus_curl() {
  local -a auth=()
  # A token raises the GitHub API rate limit; nothing else reads it.
  if [[ -n "${GH_TOKEN:-}" ]] && [[ "$1" = https://api.github.com/* ]]; then
    auth=(-H "Authorization: Bearer $GH_TOKEN")
  fi
  curl --proto '=https' --tlsv1.2 -fsSL --retry 3 -A "$corpus_ua" ${auth[@]+"${auth[@]}"} "$@"
}

# Prints the body URL $1 answers.
corpus_get() { corpus_curl "$1"; }

# Downloads the one file at URL $1 to $2.
corpus_download() { corpus_curl "$1" -o "$2"; }

corpus_api() { corpus_curl "$1" -H 'Accept: application/vnd.github+json'; }

# The commit a tag of $1 resolves to. A tag is mutable, so the provenance
# records the commit; an annotated tag needs the extra dereference hop.
corpus_resolve_tag() {
  local repo="$1" tag="$2" ref kind sha url
  ref="$(corpus_api "https://api.github.com/repos/$repo/git/ref/tags/$tag")" ||
    die "cannot resolve tag $tag of $repo"
  kind="$(jq -r '.object.type // empty' <<< "$ref")"
  sha="$(jq -r '.object.sha // empty' <<< "$ref")"
  if [[ "$kind" = "tag" ]]; then
    url="$(jq -r '.object.url // empty' <<< "$ref")"
    sha="$(corpus_api "$url" | jq -r '.object.sha // empty')"
  fi
  grep -qE '^[0-9a-f]{40}$' <<< "$sha" || die "tag $tag of $repo resolves to no commit"
  printf '%s\n' "$sha"
}

# The committer date of commit $2 of $1, as GitHub records it.
corpus_commit_date() {
  local repo="$1" commit="$2"
  corpus_api "https://api.github.com/repos/$repo/commits/$commit" |
    jq -r '.commit.committer.date // empty'
}

# The newest commit of the default branch of $1 that touches the path $2.
corpus_newest_change() {
  local repo="$1" path="$2" branch
  branch="$(corpus_api "https://api.github.com/repos/$repo" | jq -r '.default_branch // empty')"
  [[ -n "$branch" ]] || die "cannot read the default branch of $repo"
  corpus_api "https://api.github.com/repos/$repo/commits?path=$path&sha=$branch&per_page=1" |
    jq -r '.[0].sha // empty'
}

# Downloads $1 at commit $2 into the scratch directory $3 and prints the
# extracted root. The archive's top directory carries the commit, which is the
# proof that the bytes on disk are the pinned ones.
corpus_fetch() {
  local repo="$1" commit="$2" into="$3" root
  corpus_download "https://codeload.github.com/$repo/tar.gz/$commit" "$into/corpus.tar.gz" ||
    die "download of $repo at $commit failed"
  mkdir -p "$into/tree"
  tar -xzf "$into/corpus.tar.gz" -C "$into/tree"
  root="$into/tree/${repo##*/}-$commit"
  [[ -d "$root" ]] || die "the archive of $repo does not carry commit $commit"
  printf '%s\n' "$root"
}

# Copies each named path from the archive root $1 to $2, keeping the upstream
# layout so a vendored file can be compared with its source by path.
corpus_take() {
  local src="$1" dest="$2" path
  shift 2
  for path in "$@"; do
    [[ -e "$src/$path" ]] || die "the archive has no $path"
    mkdir -p "$dest/$(dirname "$path")"
    cp -R "$src/$path" "$dest/$path"
  done
}

corpus_sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }

corpus_sha1() { shasum -a 1 "$1" | cut -d' ' -f1; }

# One digest over a whole vendored tree: sha256 of the sorted per-file
# `sha256  path` listing, with the provenance stamp itself left out so the
# digest covers only upstream bytes.
corpus_tree_digest() {
  local tree="$1"
  (
    cd "$tree" || exit 1
    find . -type f ! -name PROVENANCE.md -print0 | LC_ALL=C sort -z |
      xargs -0 shasum -a 256 |
      shasum -a 256 | cut -d' ' -f1
  )
}

corpus_file_count() {
  find "$1" -type f ! -name PROVENANCE.md | wc -l | tr -d '[:space:]'
}

corpus_fetched() { date -u +%Y-%m-%d; }

# The value after `- <Label>:` in the PROVENANCE.md $1, backticks removed.
corpus_provenance_value() {
  local file="$1" label="$2"
  awk -v label="- $label:" '
    index($0, label) == 1 {
      v = substr($0, length(label) + 1)
      gsub(/`/, "", v); gsub(/^[[:space:]]+|[[:space:]]+$/, "", v)
      print v; exit
    }' "$file"
}

# The first backticked sha256 on or after the line `- <Label>` of the
# PROVENANCE.md $1, so a label whose value wraps still reads.
corpus_provenance_digest() {
  local file="$1" label="$2"
  awk -v label="- $label" '
    found { if (match($0, /`[0-9a-f]{64}`/)) { print substr($0, RSTART + 1, 64); exit } }
    index($0, label) == 1 { found = 1; if (match($0, /`[0-9a-f]{64}`/)) { print substr($0, RSTART + 1, 64); exit } }
  ' "$file"
}

# corpus_check_pin PROVENANCE LABEL WANT: the `- LABEL:` line of PROVENANCE
# names WANT (the pin docs/VERSIONS.md records).
corpus_check_pin() {
  local file="$1" label="$2" want="$3" got
  got="$(corpus_provenance_value "$file" "$label")"
  grep -qF -- "$want" <<< "$got" ||
    corpus_fail "$file names $label '$got', $corpus_matrix pins $want"
}

# corpus_check_tree TREE PROVENANCE LABEL: TREE still hashes to the digest
# the `- LABEL` line of PROVENANCE records.
corpus_check_tree() {
  local tree="$1" file="$2" label="$3" want got
  want="$(corpus_provenance_digest "$file" "$label")"
  got="$(corpus_tree_digest "$tree")"
  [[ "$got" = "$want" ]] ||
    corpus_fail "$tree hashes to $got, $file records ${want:-nothing}; a vendored file was edited, added or removed"
}

# corpus_check_provenance DEST: the tree has its PROVENANCE.md, or the check
# stops here.
corpus_check_provenance() {
  local dest="$1"
  [[ -f "$dest/PROVENANCE.md" ]] || die "$dest/PROVENANCE.md is missing; run scripts/vendor/$corpus_script.sh"
}
