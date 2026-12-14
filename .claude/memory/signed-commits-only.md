---
name: signed-commits-only
description: Every commit and tag is signed with the configured key; never turn signing off with commit.gpgsign=false, --no-gpg-sign or --no-sign (owner 2026-12-15)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every commit and every tag carries a valid signature from the key git is
configured with, so GitHub shows it as verified.

**Why:** owner, 2026-12-15, after a session pushed three unsigned commits:
"that is never allowed only signed commits".

**How to apply:** commit with the repository's signing configuration as it
is; never pass `-c commit.gpgsign=false`, `--no-gpg-sign` or `--no-sign`,
and never change `commit.gpgsign` or `tag.gpgsign`.
`.claude/hooks/block_dangerous.sh` refuses all of these. If signing fails,
stop and tell the owner; never commit unsigned instead. An unsigned commit
already pushed to a pull-request branch is re-signed with
`git rebase --gpg-sign --force-rebase <base>` and pushed with
`--force-with-lease`, never on `main`.
